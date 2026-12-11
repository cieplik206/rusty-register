//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Grouped/GroupPriceTest.php`.

#![allow(non_snake_case)]

use laravel::testing::prelude::*;

use super::super::first_associated_product;
use crate::support::datasets::CUSTOMER_GROUPS;
use crate::support::product::create_grouped_product;
use crate::support::shop::{Shopper, set_customer_group_price};

#[laravel::test]
async fn should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product(app, CUSTOMER_GROUPS[0])
        .await
}

#[laravel::test]
async fn should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product(app, CUSTOMER_GROUPS[1])
        .await
}

#[laravel::test]
async fn should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product(app, CUSTOMER_GROUPS[2])
        .await
}

#[laravel::test]
async fn should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product__dataset_wholesale_cus_b49ebd9f(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product(app, CUSTOMER_GROUPS[3])
        .await
}

async fn should_apply_a_fixed_customer_group_price_to_an_associated_product_of_a_grouped_product(
    app: Application,
    (_, price_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    set_customer_group_price(
        &first_associated_product(&product).await?,
        price_groups,
        "fixed",
        700.0,
        1,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 700.0, 0)
        .assert_cart_item_price(&response, 500.0, 1);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product__dataset_every_20f8bb8e(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product(
        app,
        CUSTOMER_GROUPS[0],
    )
    .await
}

#[laravel::test]
async fn should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product(
        app,
        CUSTOMER_GROUPS[1],
    )
    .await
}

#[laravel::test]
async fn should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product__dataset_gener_7724271b(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product(
        app,
        CUSTOMER_GROUPS[2],
    )
    .await
}

#[laravel::test]
async fn should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product__dataset_whole_0afd34c4(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product(
        app,
        CUSTOMER_GROUPS[3],
    )
    .await
}

async fn should_apply_a_percentage_customer_group_discount_to_an_associated_product_of_a_grouped_product(
    app: Application,
    (_, price_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    set_customer_group_price(
        &first_associated_product(&product).await?,
        price_groups,
        "discount",
        20.0,
        1,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0)
        .assert_cart_item_price(&response, 500.0, 1);
    Ok(())
}

#[laravel::test]
async fn should_not_apply_a_customer_group_price_set_for_another_group_to_an_associated_product_of_a_grouped_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    set_customer_group_price(&first_associated_product(&product).await?, &[3], "fixed", 700.0, 1).await?;

    shop.act_as_customer_group(Some(2)).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 1000.0, 0);
    Ok(())
}
