//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Configurable/SpecialPriceTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;

use super::super::first_variant;
use crate::support::assert_price;
use crate::support::datasets::SPECIAL_PRICE_WINDOWS;
use crate::support::product::create_configurable_product;
use crate::support::shop::{Shopper, listed_price, set_special_price_in_force, set_special_price_on_product};

#[laravel::test]
async fn should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force__dataset_in_e45f69cd(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[0],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force__dataset_af_fc05cc5d(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[1],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force__dataset_be_a6a3d216(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[2],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force__dataset_wi_a87cdd21(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[3],
    )
    .await
}

async fn should_charge_a_configurable_variant_at_its_special_price_only_while_the_special_price_is_in_force(
    app: Application,
    (_, from_in_days, to_in_days, expected_price): (&str, Option<i64>, Option<i64>, f64),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_configurable_product(&[1000.0]).await?;

    set_special_price_in_force(&first_variant(&product), 800.0, from_in_days, to_in_days).await?;

    let response = shop.add_configurable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, expected_price, 0);
    Ok(())
}

#[laravel::test]
async fn should_list_a_configurable_product_at_the_special_price_of_its_cheapest_variant(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_configurable_product(&[1000.0, 1200.0]).await?;

    set_special_price_on_product(&first_variant(&product), 750.0, None, None).await?;

    assert_price(750.0, listed_price(&product).await?, None);
    Ok(())
}
