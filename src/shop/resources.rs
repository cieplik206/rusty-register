//! Port of `packages/Webkul/Shop/src/Http/Resources`: the storefront API's JSON shape of its models.

pub mod cart;

use laravel::pagination::Paginator;
use laravel::storage;
use serde_json::{Map, Value, json};

use crate::image_cache::{self, CATEGORY_IMAGES};
use crate::models::category::{Category, CategoryTranslation};
use crate::models::customer::Wishlist;
use crate::models::product::Product;
use crate::product::data::{Loader, ProductData};
use crate::product::helpers::product_image;
use crate::product::{prices, review, types};
use crate::support::{core, php, translator};

/// `JsonResource::collection($paginator)->response()->getData(true)`: the page's items under
/// `data`, the paginator's urls under `links` and the rest of it under `meta`
/// (`PaginatedResourceResponse::paginationInformation`).
pub fn paginated_collection(items: Vec<Value>, total: u64, per_page: u64, current_page: u64) -> laravel::Result<Value> {
    let mut paginated = match serde_json::to_value(Paginator::new(items, total, per_page, current_page))? {
        Value::Object(paginated) => paginated,
        _ => Map::new(),
    };

    let data = paginated.remove("data").unwrap_or(Value::Array(Vec::new()));

    let links = json!({
        "first": paginated.remove("first_page_url").unwrap_or(Value::Null),
        "last": paginated.remove("last_page_url").unwrap_or(Value::Null),
        "prev": paginated.remove("prev_page_url").unwrap_or(Value::Null),
        "next": paginated.remove("next_page_url").unwrap_or(Value::Null),
    });

    Ok(json!({
        "data": data,
        "links": links,
        "meta": paginated,
    }))
}

/// A translated attribute of an Astrotomic `Translatable` model: the current locale's translation,
/// else the fallback locale's when the current one is missing or empty
/// (`getAttributeOrFallback` with `use_fallback` and `use_property_fallback` on).
pub fn translated<T>(
    translations: &[T],
    locale_of: impl Fn(&T) -> &str,
    value_of: impl Fn(&T) -> Option<String>,
) -> Option<String> {
    let of = |locale: &str| translations.iter().find(|translation| locale_of(translation) == locale);

    let current = of(&translator::locale()).and_then(&value_of);

    match current {
        Some(value) if !value.is_empty() => Some(value),
        current => of(&translator::fallback_locale()).and_then(&value_of).or(current),
    }
}

/// `$category->translate($locale)`: the locale's translation, else the fallback locale's.
fn translation_for<'a>(translations: &'a [CategoryTranslation], locale: &str) -> Option<&'a CategoryTranslation> {
    translations
        .iter()
        .find(|translation| translation.locale == locale)
        .or_else(|| {
            let fallback = translator::fallback_locale();
            translations.iter().find(|translation| translation.locale == fallback)
        })
}

async fn category_translations(category: &Category) -> laravel::Result<Vec<CategoryTranslation>> {
    CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category.id))
        .order_by(CategoryTranslation::id)
        .get()
        .await
}

/// `filled($path) && Storage::exists($path)`.
async fn has_stored_image(path: Option<&str>) -> laravel::Result<bool> {
    match path.filter(|path| !path.trim().is_empty()) {
        Some(path) => storage::exists(path).await,
        None => Ok(false),
    }
}

/// Port of `(new CategoryResource($category))->resolve(request())`: the category as the storefront
/// category API hands it out on the current channel, its `logo` and `banner` carrying the image
/// urls of the theme's category images and their alt text, each left out when its file is gone.
pub async fn category_resource(category: &Category) -> laravel::Result<Map<String, Value>> {
    let translations = category_translations(category).await?;
    let field = |value_of: fn(&CategoryTranslation) -> Option<String>| {
        translated(&translations, |translation| translation.locale.as_str(), value_of)
    };

    let name = field(|translation| Some(translation.name.clone()));

    let mut resource = Map::new();
    resource.insert(String::from("id"), json!(category.id));
    resource.insert(String::from("parent_id"), json!(category.parent_id));
    resource.insert(String::from("name"), json!(name));
    resource.insert(
        String::from("slug"),
        json!(field(|translation| Some(translation.slug.clone()))),
    );
    resource.insert(String::from("status"), json!(i32::from(category.status)));
    resource.insert(String::from("position"), json!(category.position));
    resource.insert(String::from("display_mode"), json!(category.display_mode));
    resource.insert(
        String::from("description"),
        json!(field(|translation| translation.description.clone())),
    );

    for (key, path, alt) in [
        (
            "logo",
            category.logo_path.as_deref(),
            field(|translation| translation.logo_alt.clone()),
        ),
        (
            "banner",
            category.banner_path.as_deref(),
            field(|translation| translation.banner_alt.clone()),
        ),
    ] {
        if !has_stored_image(path).await? {
            continue;
        }

        let mut urls = image_cache::image_urls(path.unwrap_or_default(), Some(CATEGORY_IMAGES)).await?;
        urls.insert(
            String::from("alt"),
            json!(alt.filter(|alt| !alt.is_empty()).or_else(|| name.clone())),
        );

        resource.insert(String::from(key), Value::Object(urls));
    }

    resource.insert(
        String::from("meta"),
        json!({
            "title": field(|translation| translation.meta_title.clone()),
            "keywords": field(|translation| translation.meta_keywords.clone()),
            "description": field(|translation| translation.meta_description.clone()),
        }),
    );
    resource.insert(String::from("translations"), serde_json::to_value(&translations)?);
    resource.insert(String::from("additional"), json!(category.additional));

    Ok(resource)
}

/// Port of `CategoryTreeResource::toArray`, with the children `toTree()` nested under it.
pub fn category_tree_resource(
    category: &Category,
    translations: &[CategoryTranslation],
    children: Vec<Value>,
) -> Value {
    let core = core::current();
    let field = |value_of: fn(&CategoryTranslation) -> Option<String>| {
        translated(translations, |translation| translation.locale.as_str(), value_of)
    };

    let current_locale = core
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_default();
    let slug = match translation_for(translations, &current_locale) {
        Some(translation) => Some(translation.slug.clone()),
        // `core()->getDefaultLocaleCodeFromDefaultChannel()`.
        None => core
            .default_channel()
            .and_then(|channel| core.channel_default_locale(channel))
            .and_then(|locale| translation_for(translations, &locale.code))
            .map(|translation| translation.slug.clone()),
    };

    json!({
        "id": category.id,
        "parent_id": category.parent_id,
        "name": field(|translation| Some(translation.name.clone())),
        "slug": field(|translation| Some(translation.slug.clone())),
        "url": core::site_url(&slug.unwrap_or_default()),
        "status": i32::from(category.status),
        "children": children,
    })
}

/// What both product resources read of a product: its data, its type's prices and its reviews.
async fn product_fields(
    product: &Product,
    customer_id: Option<u32>,
) -> laravel::Result<(ProductData, Map<String, Value>)> {
    let core = core::load().await?;
    let data = Loader::new().load(product).await?;
    let (channel_id, group_id) = types::current_pricing().await?;

    let is_wishlist = match customer_id {
        Some(customer_id) => {
            Wishlist::query()
                .filter(Wishlist::customer_id.eq(customer_id))
                .filter(Wishlist::channel_id.eq(channel_id))
                .filter(Wishlist::product_id.eq(product.id))
                .count()
                .await?
                > 0
        }
        None => false,
    };

    let minimal = types::minimal_price_of(&data, channel_id, group_id);

    let mut fields = Map::new();
    fields.insert(String::from("id"), json!(product.id));
    fields.insert(String::from("sku"), json!(product.sku));
    fields.insert(String::from("name"), data.value("name"));
    fields.insert(String::from("url_key"), data.value("url_key"));
    fields.insert(
        String::from("base_image"),
        Value::Object(product_image::get_product_base_image(product).await?),
    );
    fields.insert(String::from("is_new"), json!(data.flag("new")));
    fields.insert(String::from("is_featured"), json!(data.flag("featured")));
    fields.insert(String::from("on_sale"), json!(prices::have_discount(&data).await?));
    fields.insert(String::from("is_saleable"), json!(types::is_saleable(&data)));
    fields.insert(String::from("is_wishlist"), json!(is_wishlist));
    fields.insert(String::from("min_price"), json!(core.format_price(Some(minimal), None)));

    Ok((data, fields))
}

async fn reviews(product: &Product) -> laravel::Result<(Value, Value)> {
    Ok((
        json!({
            "average": review::average_rating(product).await?,
            "total": review::total_rating(product).await?,
        }),
        json!({ "total": review::total_reviews(product).await? }),
    ))
}

/// Port of `Webkul\Shop\Http\Resources\ProductResource::toArray`: the product as the storefront
/// API shows it, `is_wishlist` read for the customer signed in through the `customer` guard.
pub async fn product_resource(product: &Product, customer_id: Option<u32>) -> laravel::Result<Value> {
    let (data, mut fields) = product_fields(product, customer_id).await?;
    let (ratings, reviews) = reviews(product).await?;

    let mut resource = Map::new();
    for key in ["id", "sku", "name"] {
        resource.insert(String::from(key), fields.remove(key).unwrap_or(Value::Null));
    }
    resource.insert(String::from("description"), data.value("description"));
    for key in ["url_key", "base_image"] {
        resource.insert(String::from(key), fields.remove(key).unwrap_or(Value::Null));
    }
    resource.insert(
        String::from("images"),
        serde_json::to_value(product_image::get_gallery_images(Some(product)).await?)?,
    );
    for key in [
        "is_new",
        "is_featured",
        "on_sale",
        "is_saleable",
        "is_wishlist",
        "min_price",
    ] {
        resource.insert(String::from(key), fields.remove(key).unwrap_or(Value::Null));
    }
    resource.insert(String::from("prices"), prices::product_prices(&data).await?);
    resource.insert(String::from("price_html"), json!(prices::price_html(&data).await?));
    resource.insert(String::from("ratings"), ratings);
    resource.insert(String::from("reviews"), reviews);

    Ok(Value::Object(resource))
}

/// Port of `Webkul\Shop\Http\Resources\ProductCardResource::toArray`: the product resource
/// with a plain-text summary and no gallery.
pub async fn product_card_resource(product: &Product, customer_id: Option<u32>) -> laravel::Result<Value> {
    let (data, mut fields) = product_fields(product, customer_id).await?;
    let (ratings, reviews) = reviews(product).await?;

    let description = php::strip_tags(&data.text("short_description").unwrap_or_default());
    let summary = description.split_whitespace().collect::<Vec<_>>().join(" ");
    fields.insert(
        String::from("short_description"),
        json!(php::str_limit(&summary, 200, "...")),
    );
    fields.insert(String::from("price_html"), json!(prices::price_html(&data).await?));
    fields.insert(String::from("ratings"), ratings);
    fields.insert(String::from("reviews"), reviews);

    Ok(Value::Object(fields))
}
