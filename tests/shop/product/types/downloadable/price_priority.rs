//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Downloadable/PricePriorityTest.php`.

use laravel::testing::prelude::*;
use serde_json::json;

use super::super::special_price_in_force;
use crate::support::product::create_downloadable_product;
use crate::support::shop::{
    Shopper, create_cart_rule_for_pricing, create_catalog_rule_for_pricing, set_customer_group_price,
};

// Special Price vs Catalog Rule

#[laravel::test]
async fn should_charge_a_downloadable_product_at_its_special_price_when_it_beats_the_catalog_rule(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(special_price_in_force(500.0, 350.0).await?, &[0.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 350.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_charge_a_downloadable_product_at_the_catalog_rule_price_when_it_beats_the_special_price(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(special_price_in_force(500.0, 350.0).await?, &[0.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 50 }),
        &[1, 2, 3],
    )
    .await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 250.0, 0);
    Ok(())
}

// Group Price As Floor

#[laravel::test]
async fn should_charge_a_downloadable_product_at_its_customer_group_price_when_it_beats_the_special_price(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(
        json!({
            "price": { "float_value": 500 },
            "special_price": { "float_value": 350 },
        }),
        &[0.0],
    )
    .await?;

    set_customer_group_price(&product, &[1], "fixed", 250.0, 1).await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 250.0, 0);
    Ok(())
}

// Links And Cart Rule Stacking

#[laravel::test]
async fn should_add_the_price_of_the_chosen_links_on_top_of_the_special_price_of_a_downloadable_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(
        json!({
            "price": { "float_value": 500 },
            "special_price": { "float_value": 350 },
        }),
        &[10.0, 20.0],
    )
    .await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 380.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_take_a_cart_rule_discount_off_the_special_price_of_a_downloadable_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_downloadable_product(
        json!({
            "price": { "float_value": 500 },
            "special_price": { "float_value": 350 },
        }),
        &[0.0],
    )
    .await?;

    create_cart_rule_for_pricing(json!({ "action_type": "by_fixed", "discount_amount": 50 }), &[1, 2, 3]).await?;

    let response = shop.add_downloadable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 350.0, 0)
        .assert_cart_discount(&response, 50.0);
    Ok(())
}
