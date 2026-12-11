//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Downloadable/SpecialPriceTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::datasets::SPECIAL_PRICE_WINDOWS;
use crate::support::product::create_downloadable_product;
use crate::support::shop::{Shopper, set_special_price_in_force};

#[laravel::test]
async fn should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_in_505e5f3a(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[0],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_af_0aeb310f(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[1],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_be_ed5801cc(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[2],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_wi_13c8d729(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[3],
    )
    .await
}

async fn should_charge_a_downloadable_product_at_its_special_price_only_while_the_special_price_is_in_force(
    app: Application,
    (_, from_in_days, to_in_days, expected_price): (&str, Option<i64>, Option<i64>, f64),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(json!({ "price": { "float_value": 1000 } }), &[0.0]).await?;

    set_special_price_in_force(&product, 800.0, from_in_days, to_in_days).await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, expected_price, 0);
    Ok(())
}
