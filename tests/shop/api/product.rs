//! Port of `packages/Webkul/Shop/tests/Feature/API/ProductTest.php`.

use app::support::core;
use app::support::routes::Param;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::create_simple_product;
use crate::support::route_with;
use crate::support::shop::Shopper;

fn products_index(params: &[(&str, &str)]) -> String {
    route_with(
        "shop.api.products.index",
        params
            .iter()
            .map(|(key, value)| Param::Named((*key).into(), (*value).into()))
            .collect(),
    )
}

// Product Listing API

#[laravel::test]
async fn should_list_only_new_products_when_asked_for_them(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let response = Shopper::new(&app)
        .get_json(products_index(&[("new", "1"), ("sort", "created_at-desc")]))
        .await;
    response.assert_ok().assert_json_path("data.0.id", product.id);

    for listed in response.json()["data"].as_array().into_iter().flatten() {
        assert_eq!(listed["is_new"], Value::Bool(true));
    }
    Ok(())
}

#[laravel::test]
async fn should_list_only_featured_products_when_asked_for_them(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let response = Shopper::new(&app)
        .get_json(products_index(&[("featured", "1"), ("sort", "created_at-desc")]))
        .await;
    response.assert_ok().assert_json_path("data.0.id", product.id);

    for listed in response.json()["data"].as_array().into_iter().flatten() {
        assert_eq!(listed["is_featured"], Value::Bool(true));
    }
    Ok(())
}

#[laravel::test]
async fn should_list_the_newest_product_first_when_sorted_by_creation_date(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let response = Shopper::new(&app)
        .get_json(products_index(&[("sort", "created_at-desc")]))
        .await;

    response.assert_ok();
    assert!(response.json()["data"].is_array(), "`data` should be an array.");
    response
        .assert_json_path("data.0.id", product.id)
        .assert_json_path("data.0.sku", &product.sku);
    Ok(())
}

#[laravel::test]
async fn should_leave_inactive_products_out_of_the_listing(app: Application) -> laravel::Result<()> {
    let channel_code = core::load().await?.current_channel_code().map(str::to_owned);

    let product = create_simple_product(json!({
        "status": { "boolean_value": false, "channel": channel_code },
    }))
    .await?;

    Shopper::new(&app)
        .get_json(products_index(&[("sort", "created_at-desc")]))
        .await
        .assert_ok()
        .assert_json_missing(json!({ "id": product.id }));
    Ok(())
}
