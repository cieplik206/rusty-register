//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Simple/SpecialPriceTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::assert_price;
use crate::support::datasets::SPECIAL_PRICE_WINDOWS;
use crate::support::product::create_simple_product;
use crate::support::shop::{Shopper, listed_price, set_special_price_in_force, set_special_price_on_product};

#[laravel::test]
async fn should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_inside_i_85c6eda1(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[0],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_after_it_21d977d9(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[1],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_before_i_57829b45(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[2],
    )
    .await
}

#[laravel::test]
async fn should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force__dataset_with_no_date_range(
    app: Application,
) -> laravel::Result<()> {
    should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force(
        app,
        SPECIAL_PRICE_WINDOWS[3],
    )
    .await
}

async fn should_charge_a_simple_product_at_its_special_price_only_while_the_special_price_is_in_force(
    app: Application,
    (_, from_in_days, to_in_days, expected_price): (&str, Option<i64>, Option<i64>, f64),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    set_special_price_in_force(&product, 800.0, from_in_days, to_in_days).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, expected_price, 0);
    Ok(())
}

#[laravel::test]
async fn should_list_a_simple_product_at_its_special_price_as_soon_as_it_is_set(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 1000 } })).await?;

    set_special_price_on_product(&product, 750.0, None, None).await?;

    assert_price(750.0, listed_price(&product).await?, None);
    Ok(())
}
