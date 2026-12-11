//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Simple/CatalogRuleTest.php`.

#![allow(non_snake_case)]

use app::models::product::ProductPriceIndex;
use app::product::indexers::PriceIndexer;
use app::support::core;
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::assert_price;
use crate::support::datasets::CUSTOMER_GROUPS;
use crate::support::product::create_simple_product;
use crate::support::shop::{Shopper, create_catalog_rule_for_pricing, listed_price};

/// `(new Cursor(['products.id' => $productId]))->encode()`: the cursor a batched reindex of the
/// products leaves in the request's query.
fn products_cursor(product_id: u32) -> String {
    let parameters = format!(r#"{{"products.id":{product_id},"_pointsToNextItems":true}}"#);

    base64_encode(parameters.as_bytes())
        .replace('+', "-")
        .replace('/', "_")
        .replace('=', "")
}

/// PHP's `base64_encode`.
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let triple = chunk.iter().enumerate().fold(0u32, |triple, (index, byte)| {
            triple | u32::from(*byte) << (16 - 8 * index)
        });

        for index in 0..4 {
            if index <= chunk.len() {
                encoded.push(ALPHABET[(triple >> (18 - 6 * index) & 0x3f) as usize] as char);
            } else {
                encoded.push('=');
            }
        }
    }

    encoded
}

/// `request()->query->add(['cursor' => $cursor])`: the request the code that runs next sees
/// carries the cursor in its query.
fn leave_cursor_in_the_request(cursor: &str) {
    core::use_request(&format!("/?cursor={cursor}"));
}

// Discounts

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_simple_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_simple_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_simple_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_simple_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_percentage_catalog_rule_to_a_simple_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_simple_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_simple_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_simple_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_simple_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_simple_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_fixed_catalog_rule_to_a_simple_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_fixed", "discount_amount": 150 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 850.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_not_apply_a_catalog_rule_limited_to_another_customer_group_to_a_simple_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    create_catalog_rule_for_pricing(json!({ "action_type": "by_percent", "discount_amount": 20 }), &[3]).await?;

    shop.act_as_customer_group(Some(2)).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 1000.0, 0);
    Ok(())
}

// Batched Reindexing

#[laravel::test]
async fn should_reprice_the_products_of_a_saved_catalog_rule_when_an_earlier_batched_reindex_left_its_cursor_in_the_request(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    leave_cursor_in_the_request(&products_cursor(product.id));

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    assert_price(800.0, listed_price(&product).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_reprice_every_product_in_a_full_price_reindex_when_an_earlier_batched_reindex_left_its_cursor_in_the_request(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    update!(ProductPriceIndex::query().filter(ProductPriceIndex::product_id.eq(product.id)) {
        min_price: Decimal::from(1000),
    })
    .await?;

    leave_cursor_in_the_request(&products_cursor(product.id));

    PriceIndexer.reindex_full().await?;

    assert_price(800.0, listed_price(&product).await?, None);
    Ok(())
}
