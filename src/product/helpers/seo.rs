//! Port of `packages/Webkul/Product/src/Helpers/SEO.php`.

use serde_json::{Map, Value, json};

use crate::models::category::{Category, CategoryTranslation};
use crate::models::product::{Product, ProductReview};
use crate::product::data::ProductData;
use crate::product::{images, review, types};
use crate::shop::resources::translated;
use crate::support::core::{self, config::is_truthy};
use crate::support::{php, routes};

/// `json_encode($data, JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT)`.
pub fn json_encode_hex(value: &Value) -> String {
    let json = value.to_string();
    let mut out = String::with_capacity(json.len());
    let mut characters = json.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '\\' if characters.peek() == Some(&'"') => {
                characters.next();
                out.push_str("\\u0022");
            }
            '<' => out.push_str("\\u003C"),
            '>' => out.push_str("\\u003E"),
            '&' => out.push_str("\\u0026"),
            '\'' => out.push_str("\\u0027"),
            '/' => out.push_str("\\/"),
            character if (character as u32) > 0x7f => {
                let mut buffer = [0u16; 2];
                for unit in character.encode_utf16(&mut buffer) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            character => out.push(character),
        }
    }

    out
}

/// Port of `SEO::getProductJsonLd`: the product as a schema.org `Product`, with the parts the
/// rich snippet settings show.
pub async fn get_product_json_ld(product: &ProductData) -> laravel::Result<String> {
    let core = core::load().await?;
    let show = |field: &str| is_truthy(&core.config_data(&format!("catalog.rich_snippets.products.{field}")));

    let url_key = product.text("url_key").unwrap_or_default();

    let mut data = Map::new();
    data.insert("@context".to_owned(), json!("https://schema.org/"));
    data.insert("@type".to_owned(), json!("Product"));
    data.insert("name".to_owned(), product.value("name"));
    data.insert(
        "description".to_owned(),
        json!(php::e(
            php::strip_tags(&product.text("description").unwrap_or_default()).trim()
        )),
    );
    data.insert(
        "url".to_owned(),
        json!(routes::url(
            "shop.product_or_category.index",
            vec![routes::Param::Positional(url_key)]
        )?),
    );

    if show("show_sku") {
        data.insert("sku".to_owned(), json!(product.product.sku));
    }

    if show("show_weight") {
        data.insert("weight".to_owned(), product.value("weight"));
    }

    if show("show_categories") {
        data.insert(
            "categories".to_owned(),
            json!(get_product_categories(&product.product).await?),
        );
    }

    if show("show_images") {
        data.insert("image".to_owned(), json!(get_product_images(&product.product).await?));
    }

    if show("show_reviews") {
        data.insert("review".to_owned(), json!(get_product_reviews(&product.product).await?));
    }

    if show("show_ratings") {
        data.insert(
            "aggregateRating".to_owned(),
            get_product_aggregate_rating(&product.product).await?,
        );
    }

    if show("show_offers") {
        data.insert("offers".to_owned(), get_product_offers(product).await?);
    }

    Ok(json_encode_hex(&Value::Object(data)))
}

/// `SEO::getProductCategories`: the names of the product's categories, comma separated.
pub async fn get_product_categories(product: &Product) -> laravel::Result<String> {
    let category_ids: Vec<u32> = laravel::db::table("product_categories")
        .filter(laravel::db::col("product_id").eq(product.id))
        .pluck("category_id")
        .await?;

    let categories = Category::query()
        .filter(Category::id.is_in(category_ids))
        .order_by(Category::id)
        .get()
        .await?;

    let mut names = Vec::new();
    for category in &categories {
        let translations = CategoryTranslation::query()
            .filter(CategoryTranslation::category_id.eq(category.id))
            .get()
            .await?;

        names.push(
            translated(
                &translations,
                |translation| translation.locale.as_str(),
                |translation| Some(translation.name.clone()),
            )
            .unwrap_or_default(),
        );
    }

    Ok(names.join(", "))
}

/// `app(SEO::class)->getProductImages($product)`: the full size urls of the product's stored
/// images, as the product rich snippet lists them.
pub async fn get_product_images(product: &Product) -> laravel::Result<Vec<String>> {
    // With a stored image, `product_image()->getGalleryImages()` is the cached urls of exactly the
    // stored images, so its fallback and parent branches never apply here.
    Ok(images::gallery_images(product)
        .await?
        .into_iter()
        .filter_map(|urls| urls.get("original_image_url").cloned())
        .collect())
}

/// `SEO::getProductReviews`: the product's approved reviews.
pub async fn get_product_reviews(product: &Product) -> laravel::Result<Vec<Value>> {
    let reviews = ProductReview::query()
        .filter(ProductReview::product_id.eq(product.id))
        .filter(ProductReview::status.eq("approved"))
        .order_by(ProductReview::id)
        .get()
        .await?;

    Ok(reviews
        .iter()
        .map(|review| {
            json!({
                "@type": "Review",
                "reviewRating": {
                    "@type": "Rating",
                    "ratingValue": review.rating,
                    "bestRating": "5",
                },
                "author": {
                    "@type": "Person",
                    "name": review.name,
                },
            })
        })
        .collect())
}

/// `SEO::getProductAggregateRating`.
pub async fn get_product_aggregate_rating(product: &Product) -> laravel::Result<Value> {
    Ok(json!({
        "@type": "AggregateRating",
        "ratingValue": review::average_rating(product).await?,
        "reviewCount": review::total_reviews(product).await?,
    }))
}

/// `SEO::getProductOffers`.
pub async fn get_product_offers(product: &ProductData) -> laravel::Result<Value> {
    let core = core::load().await?;
    let (channel_id, group_id) = types::current_pricing().await?;

    Ok(json!({
        "@type": "Offer",
        "priceCurrency": core.current_currency_code(),
        "price": types::minimal_price_of(product, channel_id, group_id),
        "availability": "https://schema.org/InStock",
    }))
}
