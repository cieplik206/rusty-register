//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Grouped/CartRuleTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::datasets::CUSTOMER_GROUPS;
use crate::support::product::create_grouped_product;
use crate::support::shop::{Shopper, create_cart_rule_for_pricing, create_coupon_cart_rule};

// Automatic Discounts

#[laravel::test]
async fn should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_fixed_cart_rule_discount_to_every_line_of_a_grouped_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[500.0, 500.0]).await?;

    create_cart_rule_for_pricing(json!({ "action_type": "by_fixed", "discount_amount": 50 }), rule_groups).await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_discount(&response, 100.0);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_percentage_cart_rule_discount_to_a_grouped_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_cart_rule_discount_to_a_grouped_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_percentage_cart_rule_discount_to_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_cart_rule_discount_to_a_grouped_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_percentage_cart_rule_discount_to_a_grouped_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_cart_rule_discount_to_a_grouped_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_percentage_cart_rule_discount_to_a_grouped_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_cart_rule_discount_to_a_grouped_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_percentage_cart_rule_discount_to_a_grouped_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[500.0, 500.0]).await?;

    create_cart_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 15 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_discount(&response, 150.0);
    Ok(())
}

#[laravel::test]
async fn should_not_apply_a_cart_rule_limited_to_another_customer_group_to_a_grouped_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[500.0, 500.0]).await?;

    create_cart_rule_for_pricing(json!({ "action_type": "by_fixed", "discount_amount": 50 }), &[3]).await?;

    shop.act_as_customer_group(Some(2)).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_discount(&response, 0.0);
    Ok(())
}

// Coupons

#[laravel::test]
async fn should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_fixed_coupon_discount_to_every_line_of_a_grouped_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[500.0, 500.0]).await?;

    create_coupon_cart_rule(
        "GSAVE75",
        json!({ "action_type": "by_fixed", "discount_amount": 75 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    shop.add_grouped_product_to_cart(&product, 1).await?.assert_ok();

    let response = shop.apply_coupon("GSAVE75").await;
    response.assert_ok().assert_json_path("data.coupon_code", "GSAVE75");

    shop.assert_cart_discount(&response, 150.0);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_percentage_coupon_discount_to_a_grouped_product(app: Application) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[500.0, 500.0]).await?;

    create_coupon_cart_rule(
        "GSAVE20",
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    shop.add_grouped_product_to_cart(&product, 1).await?.assert_ok();

    let response = shop.apply_coupon("GSAVE20").await;
    response.assert_ok().assert_json_path("data.coupon_code", "GSAVE20");

    shop.assert_cart_discount(&response, 200.0);
    Ok(())
}
