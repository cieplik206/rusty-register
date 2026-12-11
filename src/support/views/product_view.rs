//! The product as `shop::products.view` reads it. The Blade page injects `Product\Helpers\Review`
//! and `View`, calls the product's type instance (`getPriceHtml()`, `isSaleable()`,
//! `getCustomerGroupPricingOffers()`, ...) and the booking, configurable and bundle helpers, all
//! of which query the database. The handler resolves them up front and the converted templates
//! read them back: the product's `type_instance` holds what `getTypeInstance()` answers, its
//! relations (`grouped_products`, `downloadable_links`, `booking_products`, ...) are loaded under
//! their names, and the page's own variables (`avgRatings`, `bookingHelper`, ...) sit beside it.

use std::future::Future;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use laravel::config::Config;
use serde_json::{Map, Value, json};

use super::product_image::{PLACEHOLDER_URLS, placeholder_urls, with_base_image, with_gallery_images, with_videos};
use crate::booking_product::{TypeSlot, booking_product_of, event_ticket, slots};
use crate::models::booking_product::BookingProduct;
use crate::models::product::{
    Product, ProductDownloadableLink, ProductDownloadableLinkTranslation, ProductDownloadableSample,
    ProductDownloadableSampleTranslation,
};
use crate::omnibus::OmnibusPriceManager;
use crate::product::data::{Loader, ProductData, is_empty};
use crate::product::helpers::{bundle_option, configurable_option, seo, view};
use crate::product::type_instance::{customizable_options, is_customizable};
use crate::product::{card_family, prices, review, types};
use crate::shop::resources::translated;
use crate::support::core;

type Enricher = Arc<dyn Fn(u32) -> BoxFuture<'static, laravel::Result<Map<String, Value>>> + Send + Sync>;

#[derive(Clone, Default)]
struct ProductViewEnrichers(Vec<Enricher>);

/// Register application-specific data for the storefront product template at configuration time.
pub fn register_product_view_enricher<F>(config: &mut Config, enrich: impl Fn(u32) -> F + Send + Sync + 'static)
where
    F: Future<Output = laravel::Result<Map<String, Value>>> + Send + 'static,
{
    if config.get::<ProductViewEnrichers>().is_none() {
        config.set(ProductViewEnrichers::default());
    }
    config
        .section_mut::<ProductViewEnrichers>()
        .0
        .push(Arc::new(move |id| Box::pin(enrich(id))));
}

/// The variables of `shop::products.view` for the product.
pub async fn product_view_data(product: &Product) -> laravel::Result<Value> {
    let core = core::load().await?;
    let data = Loader::new().load(product).await?;

    let custom_attribute_values = view::get_additional_data(&data).await?;
    let attribute_data: Vec<&Value> = custom_attribute_values
        .iter()
        .filter(|item| !is_empty(&item["value"]))
        .collect();

    let percentage_ratings: Map<String, Value> = review::percentage_rating(product)
        .await?
        .into_iter()
        .map(|(star, percentage)| (star.to_string(), json!(percentage)))
        .collect();

    let booking_product = match product.r#type.as_str() {
        "booking" => booking_product_of(product.id).await?,
        _ => None,
    };

    let booking_helper = match &booking_product {
        Some(booking_product) => booking_helper(&data, booking_product).await?,
        None => Value::Null,
    };

    let family = match core.current_channel() {
        Some(channel) => card_family::for_storefront(product, channel).await?,
        None => None,
    };
    let fallback = core
        .current_channel()
        .and_then(|channel| core.channel_default_locale(channel));
    let locale = crate::support::translator::locale();
    let size_chart =
        card_family::size_chart(product.id, &locale, fallback.map_or(&locale, |locale| &locale.code)).await?;
    let size = match data.value("size").as_u64().and_then(|id| u32::try_from(id).ok()) {
        Some(id) if product.r#type == "simple" => match crate::models::attribute::AttributeOption::find(id).await? {
            Some(option) => view::option_label(&option)
                .await?
                .filter(|label| !label.trim().is_empty())
                .or(option.admin_name),
            None => None,
        },
        _ => None,
    };
    let mut page = json!({
        "blogCards":match core.current_channel(){Some(c)=>crate::blog::cards(&c.code,&locale,Some(&product.sku)).await?,None=>Vec::new()},
            "cardFamily": family,
        "singleSize": size,
        "sizeChart": size_chart,
        "stockQuantity": types::total_quantity(&data),
        "stockAlertProductId": (product.r#type == "simple" && product.parent_id.is_none() && data.flag("status")
            && data.flag("visible_individually") && data.is_available_in_channel(None) && !types::is_saleable(&data)).then_some(product.id),
        "product": product_data(&data, booking_product.as_ref(), core.config_flag("catalog.rich_snippets.products.enable")).await?,
        "avgRatings": review::average_rating(product).await?,
        "percentageRatings": percentage_ratings,
        "totalReviews": review::total_reviews(product).await?,
        "totalFeedback": review::total_feedback(product).await?,
        "customAttributeValues": custom_attribute_values,
        "attributeData": attribute_data,
        "isInclusiveTaxProductPrices": crate::tax::is_inclusive_tax_product_prices().await?,
        "bookingHelper": booking_helper,
        PLACEHOLDER_URLS: placeholder_urls(&["large"]).await?,
    });
    let config = laravel::config();
    if let Some(enrichers) = config.get::<ProductViewEnrichers>() {
        for enrich in &enrichers.0 {
            page.as_object_mut()
                .expect("product view data is an object")
                .extend(enrich(product.id).await?);
        }
    }
    Ok(page)
}

/// `$product`: its columns, its attribute values (`$product->{$code}`), what its type instance
/// answers and the relations its type's partial reads.
async fn product_data(
    data: &ProductData,
    booking_product: Option<&BookingProduct>,
    with_json_ld: bool,
) -> laravel::Result<Value> {
    let product = &data.product;
    let mut attributes = attributes(data)?;

    attributes.insert("type_instance".to_owned(), type_instance(data).await?);

    if is_customizable(product).await? {
        attributes.insert(
            "customizable_options".to_owned(),
            customizable_options_data(product).await?,
        );
    }

    match product.r#type.as_str() {
        "grouped" => {
            attributes.insert("grouped_products".to_owned(), grouped_products(data).await?);
        }
        "downloadable" => {
            attributes.insert("downloadable_samples".to_owned(), downloadable_samples(product).await?);
            attributes.insert("downloadable_links".to_owned(), downloadable_links(product).await?);
        }
        "bundle" => {
            attributes.insert(
                "bundle_config".to_owned(),
                bundle_option::get_bundle_config(data).await?,
            );
        }
        "configurable" => {
            let (display, configuration) = configurable_option::configurations(data).await?;
            attributes.insert("display_configuration".to_owned(), display);
            attributes.insert("configuration_config".to_owned(), configuration);
        }
        "booking" => {
            let booking_products = match booking_product {
                Some(booking_product) => vec![booking_product_data(booking_product).await?],
                None => Vec::new(),
            };

            attributes.insert("booking_products".to_owned(), Value::Array(booking_products));
        }
        _ => {}
    }

    attributes.insert(
        "omnibus_price_html".to_owned(),
        OmnibusPriceManager.get_omnibus_price_html(product).await?.into(),
    );

    if with_json_ld {
        attributes.insert("json_ld".to_owned(), seo::get_product_json_ld(data).await?.into());
    }

    let value = with_base_image(product, Value::Object(attributes)).await?;
    let value = with_gallery_images(product, value).await?;

    with_videos(product, value).await
}

/// The product's columns, then the value of each attribute of its family a column doesn't
/// shadow, as Bagisto's `Product::getAttribute` reads them.
fn attributes(data: &ProductData) -> laravel::Result<Map<String, Value>> {
    let mut attributes = match serde_json::to_value(&data.product)? {
        Value::Object(attributes) => attributes,
        _ => Map::new(),
    };

    for attribute in data.attributes.iter() {
        if !attributes.contains_key(&attribute.code) {
            attributes.insert(attribute.code.clone(), data.value(&attribute.code));
        }
    }

    Ok(attributes)
}

/// What the page asks `$product->getTypeInstance()`.
async fn type_instance(data: &ProductData) -> laravel::Result<Value> {
    let (channel_id, group_id) = types::current_pricing().await?;
    let minimal_price = types::minimal_price_of(data, channel_id, group_id);
    let regular_minimal_price = match types::price_index(data, channel_id, group_id) {
        Some(index) => index.regular_min_price.to_f64().unwrap_or_default(),
        None => data.price(),
    };

    Ok(json!({
        "price_html": prices::price_html(data).await?,
        "is_saleable": types::is_saleable(data),
        "show_quantity_box": types::show_quantity_box(&data.product.r#type),
        "has_variants": types::has_variants(&data.product.r#type),
        "customer_group_pricing_offers": types::customer_group_pricing_offers(&data.product).await?,
        "minimal_price": minimal_price,
        "regular_minimal_price": regular_minimal_price,
        "final_price": types::final_price_of(data, None, channel_id, group_id),
    }))
}

/// `$product->customizable_options()->with(['product', 'customizable_option_prices'])->get()`,
/// each price converted into the current currency.
async fn customizable_options_data(product: &Product) -> laravel::Result<Value> {
    let core = core::load().await?;
    let mut options = Vec::new();

    for (option, prices, translations) in customizable_options(product.id).await? {
        let mut data = serde_json::to_value(&option)?;
        data["label"] = json!(translated(
            &translations,
            |translation| translation.locale.as_str(),
            |translation| translation.label.clone(),
        ));
        data["product"] = serde_json::to_value(product)?;

        let mut converted = Vec::with_capacity(prices.len());
        for price in &prices {
            let mut price_data = serde_json::to_value(price)?;
            price_data["price"] = json!(
                core.convert_price(price.price.to_f64().unwrap_or_default(), None)
                    .await?
            );
            converted.push(price_data);
        }

        data["customizable_option_prices"] = Value::Array(converted);
        data["translations"] = serde_json::to_value(&translations)?;

        options.push(data);
    }

    Ok(Value::Array(options))
}

/// `$product->grouped_products()->orderBy('sort_order')->get()`, each with its associated
/// product and what its type instance answers.
async fn grouped_products(data: &ProductData) -> laravel::Result<Value> {
    let mut grouped: Vec<_> = data.grouped_products().iter().collect();
    grouped.sort_by_key(|(link, _)| link.sort_order);

    let mut products = Vec::with_capacity(grouped.len());

    for (link, associated) in grouped {
        let (channel_id, group_id) = types::current_pricing().await?;
        let mut associated_data = attributes(associated)?;
        associated_data.insert(
            "type_instance".to_owned(),
            json!({
                "is_saleable": types::is_saleable(associated),
                "final_price": types::final_price_of(associated, None, channel_id, group_id),
            }),
        );

        let mut link_data = serde_json::to_value(link)?;
        link_data["associated_product"] = Value::Object(associated_data);
        products.push(link_data);
    }

    Ok(Value::Array(products))
}

/// `$product->downloadable_samples`, with their translated `title`.
async fn downloadable_samples(product: &Product) -> laravel::Result<Value> {
    let samples = ProductDownloadableSample::query()
        .filter(ProductDownloadableSample::product_id.eq(product.id))
        .order_by(ProductDownloadableSample::id)
        .get()
        .await?;

    let mut data = Vec::with_capacity(samples.len());

    for sample in samples {
        let translations = ProductDownloadableSampleTranslation::query()
            .filter(ProductDownloadableSampleTranslation::product_downloadable_sample_id.eq(sample.id))
            .get()
            .await?;

        let mut sample_data = serde_json::to_value(&sample)?;
        sample_data["title"] = json!(translated(
            &translations,
            |translation| translation.locale.as_str(),
            |translation| translation.title.clone(),
        ));
        data.push(sample_data);
    }

    Ok(Value::Array(data))
}

/// `$product->downloadable_links`, with their translated `title`.
async fn downloadable_links(product: &Product) -> laravel::Result<Value> {
    let links = ProductDownloadableLink::query()
        .filter(ProductDownloadableLink::product_id.eq(product.id))
        .order_by(ProductDownloadableLink::id)
        .get()
        .await?;

    let mut data = Vec::with_capacity(links.len());

    for link in links {
        let translations = ProductDownloadableLinkTranslation::query()
            .filter(ProductDownloadableLinkTranslation::product_downloadable_link_id.eq(link.id))
            .get()
            .await?;

        let mut link_data = serde_json::to_value(&link)?;
        link_data["title"] = json!(translated(
            &translations,
            |translation| translation.locale.as_str(),
            |translation| translation.title.clone(),
        ));
        data.push(link_data);
    }

    Ok(Value::Array(data))
}

/// The booking product as the page prints it (`{{ $bookingProduct }}`): its columns and the slot
/// relations the partials load, its type's slot and the `table_slot` the calendar availability
/// reads.
async fn booking_product_data(booking_product: &BookingProduct) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(booking_product)?;

    if booking_product.r#type == "event" {
        return Ok(data);
    }

    let slot = TypeSlot::of(booking_product).await?;
    let slot_json = match &slot {
        Some(slot) => slot.to_json()?,
        None => Value::Null,
    };

    data[format!("{}_slot", booking_product.r#type)] = slot_json;

    if data.get("table_slot").is_none() {
        data["table_slot"] = Value::Null;
    }

    Ok(data)
}

/// What the booking partials ask the booking helpers (`getTodaySlotsHtml`,
/// `getWeekSlotDurations`, `getCalendarAvailability`, `getEventDate`, `getTickets`).
async fn booking_helper(data: &ProductData, booking_product: &BookingProduct) -> laravel::Result<Value> {
    let mut helper = Map::new();

    match booking_product.r#type.as_str() {
        "event" => {
            let (channel_id, group_id) = types::current_pricing().await?;
            let base_price = types::final_price_of(data, None, channel_id, group_id);

            helper.insert(
                "event_date".to_owned(),
                event_ticket::get_event_date(booking_product)?.into(),
            );
            helper.insert(
                "tickets".to_owned(),
                Value::Array(event_ticket::get_tickets(booking_product, base_price).await?),
            );
        }
        booking_type => {
            helper.insert(
                "calendar_availability".to_owned(),
                slots::get_calendar_availability(booking_product).await?,
            );

            if matches!(booking_type, "appointment" | "table") {
                let has_slot = TypeSlot::of(booking_product).await?.is_some();

                if booking_product.available_every_week.unwrap_or(false) {
                    helper.insert(
                        "today_slots_html".to_owned(),
                        slots::get_today_slots_html(booking_product).await?.into(),
                    );
                }

                helper.insert(
                    "week_slot_durations".to_owned(),
                    if has_slot {
                        Value::Array(slots::get_week_slot_durations(booking_product).await?)
                    } else {
                        Value::Array(Vec::new())
                    },
                );
            }
        }
    }

    Ok(Value::Object(helper))
}
