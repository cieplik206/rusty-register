//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Downloadable/CatalogRuleTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::assert_price;
use crate::support::datasets::CUSTOMER_GROUPS;
use crate::support::product::create_downloadable_product;
use crate::support::shop::{Shopper, create_catalog_rule_for_pricing, listed_price};

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_downloadable_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_downloadable_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_downloadable_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_downloadable_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_percentage_catalog_rule_to_a_downloadable_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(json!({ "price": { "float_value": 1000 } }), &[0.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_downloadable_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_downloadable_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_downloadable_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_downloadable_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_downloadable_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_fixed_catalog_rule_to_a_downloadable_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(json!({ "price": { "float_value": 1000 } }), &[0.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_fixed", "discount_amount": 150 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 850.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_not_apply_a_catalog_rule_limited_to_another_customer_group_to_a_downloadable_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(json!({ "price": { "float_value": 1000 } }), &[0.0]).await?;

    create_catalog_rule_for_pricing(json!({ "action_type": "by_percent", "discount_amount": 20 }), &[3]).await?;

    shop.act_as_customer_group(Some(2)).await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 1000.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_list_a_downloadable_product_at_the_catalog_rule_price_as_soon_as_the_rule_is_saved(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_downloadable_product(json!({ "price": { "float_value": 1000 } }), &[0.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    assert_price(800.0, listed_price(&product).await?, None);
    Ok(())
}
