//! Port of `packages/Webkul/Shop/tests/Feature/Product/ZeroPriceOfferTest.php`.

use app::models::product::Product;
use app::product::types;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::create_simple_product;
use crate::support::route_with;
use crate::support::shop::set_customer_group_price;

/// `$product->url_key`.
async fn url_key(product: &Product) -> laravel::Result<String> {
    match product.attribute_value("url_key").await? {
        Value::String(url_key) => Ok(url_key),
        other => Err(laravel::Error::msg(format!("The product has no url key: {other}"))),
    }
}

// Customer Group Pricing Offers

#[laravel::test]
async fn should_show_the_product_page_when_the_price_and_the_group_price_are_both_zero(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 0 } })).await?;

    set_customer_group_price(&product, &[1], "fixed", 0.0, 2).await?;

    app.get(route_with(
        "shop.product_or_category.index",
        vec![url_key(&product).await?.into()],
    ))
    .await
    .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_offer_no_discount_on_a_free_product(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 0 } })).await?;

    set_customer_group_price(&product, &[1], "fixed", 0.0, 2).await?;

    let offers = types::customer_group_pricing_offers(&product).await?;

    assert_eq!(offers.len(), 1);
    assert!(
        offers[0].contains("0.00%"),
        "expected [{}] to contain [0.00%]",
        offers[0]
    );
    Ok(())
}

#[laravel::test]
async fn should_still_work_out_the_discount_on_a_product_that_costs_something(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    set_customer_group_price(&product, &[1], "fixed", 75.0, 2).await?;

    let offers = types::customer_group_pricing_offers(&product).await?;

    assert!(
        offers[0].contains("25.00%"),
        "expected [{}] to contain [25.00%]",
        offers[0]
    );
    Ok(())
}
