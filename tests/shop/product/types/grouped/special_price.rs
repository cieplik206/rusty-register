//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Grouped/SpecialPriceTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;

use super::super::{first_associated_product, last_associated_product};
use crate::support::assert_price;
use crate::support::datasets::SPECIAL_PRICE_WINDOWS;
use crate::support::product::create_grouped_product;
use crate::support::shop::{Shopper, listed_price, set_special_price_in_force, set_special_price_on_product};

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_e8dc5061(
    app: Application,
) -> laravel::Result<()> {
    should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_in_force(app, SPECIAL_PRICE_WINDOWS[0]).await
}

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_96eb2c28(
    app: Application,
) -> laravel::Result<()> {
    should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_in_force(app, SPECIAL_PRICE_WINDOWS[1]).await
}

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_56e32ab9(
    app: Application,
) -> laravel::Result<()> {
    should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_in_force(app, SPECIAL_PRICE_WINDOWS[2]).await
}

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_d00c145d(
    app: Application,
) -> laravel::Result<()> {
    should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_in_force(app, SPECIAL_PRICE_WINDOWS[3]).await
}

async fn should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_only_while_the_special_price_is_in_force(
    app: Application,
    (_, from_in_days, to_in_days, expected_price): (&str, Option<i64>, Option<i64>, f64),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    set_special_price_in_force(
        &first_associated_product(&product).await?,
        800.0,
        from_in_days,
        to_in_days,
    )
    .await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, expected_price, 0)
        .assert_cart_item_price(&response, 500.0, 1);
    Ok(())
}

#[laravel::test]
async fn should_list_a_grouped_product_at_the_lowest_special_price_among_its_associated_products(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    set_special_price_on_product(&last_associated_product(&product).await?, 350.0, None, None).await?;

    assert_price(350.0, listed_price(&product).await?, None);
    Ok(())
}
