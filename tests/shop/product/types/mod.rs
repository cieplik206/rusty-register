//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types`: how each product type is priced
//! in the cart and listed, under cart rules, catalog rules, group prices and special prices.

mod bundle;
mod configurable;
mod downloadable;
mod grouped;
mod simple;
mod t_virtual;

use app::models::category::{Category, CategoryTranslation};
use app::models::product::Product;
use app::support::{core, php};
use laravel::db::{self, values};
use laravel::time::{Dates, ToSpan};
use serde_json::{Value, json};

/// The overrides of a product priced at `price` with a special price of `special_price` in force
/// from yesterday to a month from now in the current channel:
///
/// ```php
/// 'price' => ['float_value' => $price],
/// 'special_price' => ['float_value' => $specialPrice],
/// 'special_price_from' => ['date_value' => now()->subDay()->format('Y-m-d'), 'channel' => core()->getCurrentChannelCode()],
/// 'special_price_to' => ['date_value' => now()->addMonth()->format('Y-m-d'), 'channel' => core()->getCurrentChannelCode()],
/// ```
pub async fn special_price_in_force(price: f64, special_price: f64) -> laravel::Result<Value> {
    let channel = core::load()
        .await?
        .current_channel_code()
        .map(str::to_owned)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    Ok(json!({
        "price": { "float_value": price },
        "special_price": { "float_value": special_price },
        "special_price_from": {
            "date_value": php::now().minus(1.day()).format("%Y-%m-%d").to_string(),
            "channel": channel,
        },
        "special_price_to": {
            "date_value": php::now().plus(1.month()).format("%Y-%m-%d").to_string(),
            "channel": channel,
        },
    }))
}

/// `Category::factory()->has(CategoryTranslation::factory(), 'translations')->create()`.
pub async fn category_with_translation() -> laravel::Result<Category> {
    Category::factory()
        .has(Category::translations, CategoryTranslation::factory())
        .create()
        .await
}

/// `$product->categories()->attach($categoryId)`.
pub async fn attach_category(product: &Product, category_id: u32) -> laravel::Result<()> {
    db::table("product_categories")
        .insert(values! { product_id: product.id, category_id: category_id })
        .await?;

    Ok(())
}

/// `$product->variants->first()`.
pub fn first_variant(product: &Product) -> Product {
    product.variants[0].clone()
}

/// `$product->bundle_options->first()->bundle_option_products->first()->product`.
pub async fn first_bundle_option_product(product: &Product) -> laravel::Result<Product> {
    let option_product = &product.bundle_options[0].bundle_option_products[0];

    Product::query().find_or_fail(option_product.product_id).await
}

/// `$product->grouped_products->first()->associated_product`.
pub async fn first_associated_product(product: &Product) -> laravel::Result<Product> {
    let grouped = &product.grouped_products[0];

    Product::query().find_or_fail(grouped.associated_product_id).await
}

/// `$product->grouped_products->last()->associated_product`.
pub async fn last_associated_product(product: &Product) -> laravel::Result<Product> {
    let grouped = &product.grouped_products[product.grouped_products.len() - 1];

    Product::query().find_or_fail(grouped.associated_product_id).await
}
