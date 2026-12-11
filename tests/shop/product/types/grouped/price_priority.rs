//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Grouped/PricePriorityTest.php`.

use laravel::testing::prelude::*;
use serde_json::json;

use super::super::first_associated_product;
use crate::support::product::create_grouped_product;
use crate::support::shop::{
    Shopper, create_cart_rule_for_pricing, create_catalog_rule_for_pricing, set_customer_group_price,
    set_special_price_on_product,
};

// Special Price vs Catalog Rule

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_its_special_price_when_it_beats_the_catalog_rule(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0]).await?;

    set_special_price_on_product(&first_associated_product(&product).await?, 800.0, None, None).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 10 }),
        &[1, 2, 3],
    )
    .await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_the_catalog_rule_price_when_it_beats_the_special_price(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0]).await?;

    set_special_price_on_product(&first_associated_product(&product).await?, 800.0, None, None).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 30 }),
        &[1, 2, 3],
    )
    .await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 700.0, 0);
    Ok(())
}

// Group Price As Floor

#[laravel::test]
async fn should_charge_an_associated_product_of_a_grouped_product_at_its_customer_group_price_when_it_beats_the_special_price(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0]).await?;

    let associated_product = first_associated_product(&product).await?;

    set_special_price_on_product(&associated_product, 800.0, None, None).await?;

    set_customer_group_price(&associated_product, &[1], "fixed", 600.0, 1).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 600.0, 0);
    Ok(())
}

// Cart Rule Stacking

#[laravel::test]
async fn should_take_a_cart_rule_discount_off_the_associated_product_price_of_a_grouped_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[800.0]).await?;

    create_cart_rule_for_pricing(json!({ "action_type": "by_fixed", "discount_amount": 50 }), &[1, 2, 3]).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0)
        .assert_cart_discount(&response, 50.0);
    Ok(())
}
