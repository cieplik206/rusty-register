//! What each product type shows of its price: `getProductPrices`, `getPriceHtml` and
//! `haveDiscount` of `Webkul\Product\Type\AbstractType` and the types overriding them.

use crate::support::views::composed as view;
use laravel::numeric::Decimal;
use serde_json::{Value, json};

use super::data::ProductData;
use super::types;
use crate::booking_product::{booking_product_of, cart as booking_cart};
use crate::support::core;

/// The four indexed prices `AbstractType` reads (`getMinimalPrice`, `getRegularMinimalPrice`,
/// `getMaximumPrice`, `getRegularMaximumPrice`), each the `price` attribute without a price index
/// for the current channel and customer group.
#[derive(Clone, Copy, Debug)]
struct Indexed {
    min: f64,
    regular_min: f64,
    max: f64,
    regular_max: f64,
}

fn indexed(data: &ProductData, channel_id: u32, group_id: u32) -> Indexed {
    let price = data.price();

    match types::price_index(data, channel_id, group_id) {
        Some(index) => Indexed {
            min: decimal(&index.min_price),
            regular_min: decimal(&index.regular_min_price),
            max: decimal(&index.max_price),
            regular_max: decimal(&index.regular_max_price),
        },
        None => Indexed {
            min: price,
            regular_min: price,
            max: price,
            regular_max: price,
        },
    }
}

fn decimal(value: &Decimal) -> f64 {
    value.to_f64().unwrap_or_default()
}

/// Pricing context shared by the products rendered together. Read the current exchange rate
/// once so a rate changed by another process is visible on the next uncached render.
pub struct StorefrontPrices {
    pub channel_id: u32,
    pub group_id: u32,
    core: std::sync::Arc<core::Core>,
    rate: f64,
}

impl StorefrontPrices {
    pub async fn load() -> laravel::Result<Self> {
        let core = core::load().await?;
        let (channel_id, group_id) = types::current_pricing().await?;
        let rate = core.convert_price(1.0, None).await?;
        Ok(Self {
            channel_id,
            group_id,
            core,
            rate,
        })
    }

    fn formatted(&self, amount: f64) -> String {
        self.core.format_price(Some(amount * self.rate), None)
    }

    fn converted(&self, amount: f64) -> Value {
        json!({"price": amount * self.rate, "formatted_price": self.formatted(amount)})
    }
}

/// Port of `AbstractType::haveDiscount` (and `Booking::haveDiscount`): whether the indexed minimal
/// price differs from the regular one.
pub async fn have_discount(data: &ProductData) -> laravel::Result<bool> {
    let (channel_id, group_id) = types::current_pricing().await?;
    have_discount_for(data, channel_id, group_id).await
}

pub(crate) async fn have_discount_for(data: &ProductData, channel_id: u32, group_id: u32) -> laravel::Result<bool> {
    let discounted =
        types::price_index(data, channel_id, group_id).is_some_and(|index| index.min_price != index.regular_min_price);

    if data.product.r#type == "booking" && !discounted {
        return booking_cart::has_ticket_on_sale(data.product.id).await;
    }

    Ok(discounted)
}

/// Port of `getProductPrices()` of the product's type.
pub async fn product_prices(data: &ProductData) -> laravel::Result<Value> {
    Ok(product_prices_for(data, &StorefrontPrices::load().await?))
}

pub(crate) fn product_prices_for(data: &ProductData, context: &StorefrontPrices) -> Value {
    let prices = indexed(data, context.channel_id, context.group_id);
    match data.product.r#type.as_str() {
        // `Configurable::getProductPrices`: the prices as indexed, not converted.
        "configurable" => json!({
            "regular": {
                "price": prices.regular_min,
                "formatted_price": context.formatted(prices.regular_min),
            },
            "final": {
                "price": prices.min,
                "formatted_price": context.formatted(prices.min),
            },
        }),
        "bundle" => json!({
            "from": {
                "regular": context.converted(prices.regular_min),
                "final": context.converted(prices.min),
            },
            "to": {
                "regular": context.converted(prices.regular_max),
                "final": context.converted(prices.max),
            },
        }),
        _ => json!({
            "regular": context.converted(data.price()),
            "final": context.converted(prices.min),
        }),
    }
}

/// Port of `getPriceHtml()` of the product's type: its prices rendered by the type's price view.
pub async fn price_html(data: &ProductData) -> laravel::Result<String> {
    price_html_for(data, &StorefrontPrices::load().await?).await
}

pub async fn price_html_for(data: &ProductData, context: &StorefrontPrices) -> laravel::Result<String> {
    let template = match data.product.r#type.as_str() {
        "configurable" => "shop.products.prices.configurable",
        "bundle" => "shop.products.prices.bundle",
        "grouped" => "shop.products.prices.grouped",
        "booking" => {
            if let Some(html) = booking_price_html(data, context).await? {
                return Ok(html);
            }

            "shop.products.prices.index"
        }
        _ => "shop.products.prices.index",
    };

    let prices = product_prices_for(data, context);

    let html = view(template, json!({ "prices": prices })).render()?;

    Ok(html.as_str().to_owned())
}

/// Port of `Booking::getPriceHtml`: "Starting from" the product's price with the cheapest ticket
/// or rental rate added, for events and rentals; `None` to fall back to the default price view.
async fn booking_price_html(data: &ProductData, context: &StorefrontPrices) -> laravel::Result<Option<String>> {
    let Some(booking_product) = booking_product_of(data.product.id).await? else {
        return Ok(None);
    };

    let Some((regular_extra, final_extra)) = booking_cart::cheapest_booking_extras(&booking_product).await? else {
        return Ok(None);
    };

    let prices = indexed(data, context.channel_id, context.group_id);

    let regular_from = prices.regular_min + regular_extra;
    let final_from = prices.min + final_extra;

    let label_key = match booking_product.r#type.as_str() {
        "event" => "shop::app.products.view.type.booking.event.starting-from",
        "rental" => "shop::app.products.view.type.booking.rental.starting-from",
        _ => return Ok(None),
    };

    let html = view(
        "shop.products.prices.booking-starting-from",
        json!({
            "label": crate::support::translator::trans(label_key, &[]),
            "prices": {
                "regular": context.converted(regular_from),
                "final": context.converted(final_from),
            },
        }),
    )
    .render()?;

    Ok(Some(html.as_str().to_owned()))
}
