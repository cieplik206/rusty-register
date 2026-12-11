//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Simple/PricePriorityTest.php`.

use laravel::testing::prelude::*;
use serde_json::json;

use super::super::special_price_in_force;
use crate::support::product::create_simple_product;
use crate::support::shop::{
    Shopper, create_cart_rule_for_pricing, create_catalog_rule_for_pricing, set_customer_group_price,
};

// Special Price vs Catalog Rule

#[laravel::test]
async fn should_charge_a_simple_product_at_its_special_price_when_it_beats_the_catalog_rule(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(special_price_in_force(1000.0, 800.0).await?).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 10 }),
        &[1, 2, 3],
    )
    .await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_charge_a_simple_product_at_the_catalog_rule_price_when_it_beats_the_special_price(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(special_price_in_force(1000.0, 800.0).await?).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 30 }),
        &[1, 2, 3],
    )
    .await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 700.0, 0);
    Ok(())
}

// Group Price As Floor

#[laravel::test]
async fn should_charge_a_simple_product_at_its_customer_group_price_when_it_beats_the_special_price(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({
        "price": { "float_value": 1000 },
        "special_price": { "float_value": 800 },
    }))
    .await?;

    set_customer_group_price(&product, &[1], "fixed", 600.0, 1).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 600.0, 0);
    Ok(())
}

// Cart Rule Stacking

#[laravel::test]
async fn should_take_a_cart_rule_discount_off_the_special_price_of_a_simple_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({
        "price": { "float_value": 1000 },
        "special_price": { "float_value": 800 },
    }))
    .await?;

    create_cart_rule_for_pricing(json!({ "action_type": "by_fixed", "discount_amount": 50 }), &[1, 2, 3]).await?;

    let response = shop.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0)
        .assert_cart_discount(&response, 50.0);
    Ok(())
}
