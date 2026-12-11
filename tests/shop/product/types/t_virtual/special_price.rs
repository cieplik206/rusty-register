//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Virtual/SpecialPriceTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::datasets::SPECIAL_PRICE_WINDOWS;
use crate::support::product::create_virtual_product;
use crate::support::shop::{Shopper, set_special_price_in_force};

#[laravel::test]
async fn should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_inside_502386a8(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[0],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_after_i_b8a6d930(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[1],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_before_718ae307(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[2],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_with_no_6b20a898(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[3],
    )
    .await
}

async fn should_charge_a_virtual_product_at_its_special_price_only_while_the_special_price_is_in_force(
    app: Application,
    (_, from_in_days, to_in_days, expected_price): (&str, Option<i64>, Option<i64>, f64),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_virtual_product(json!({ "price": { "float_value": 1000 } })).await?;

    set_special_price_in_force(&product, 800.0, from_in_days, to_in_days).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, expected_price, 0);
    Ok(())
}
