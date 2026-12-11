//! Port of `packages/Webkul/Shop/tests/Feature/API/ProductCardResourceTest.php`.

use app::models::customer::Wishlist;
use app::models::product::Product;
use app::models::user::Admin;
use app::shop::resources::product_resource;
use app::support::core;
use app::support::routes::Param;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::create_simple_product;
use crate::support::shop::Shopper;
use crate::support::{admin_session, route_with};

/// `listedProductCard($product)`: the product card the storefront products api lists for the
/// product, in a request with the extra session values.
async fn listed_product_card(shopper: &Shopper, product: &Product, session: Value) -> Option<Value> {
    let response = shopper
        .send(
            shopper
                .get(route_with(
                    "shop.api.products.index",
                    vec![Param::Named("sort".into(), "created_at-desc".into())],
                ))
                .header("content-type", "application/json")
                .header("accept", "application/json")
                .with_session(session),
        )
        .await;
    response.assert_ok();

    match response.json()["data"].take() {
        Value::Array(cards) => cards
            .into_iter()
            .find(|card| card["id"].as_u64() == Some(u64::from(product.id))),
        _ => None,
    }
}

fn assert_has_key(card: &Value, key: &str) {
    assert!(
        card.get(key).is_some(),
        "The product card should have the key `{key}`: {card}"
    );
}

fn assert_missing_key(card: &Value, key: &str) {
    assert!(
        card.get(key).is_none(),
        "The product card should not have the key `{key}`: {card}"
    );
}

// Product Card

#[laravel::test]
async fn should_omit_the_heavy_description_and_gallery_fields_from_the_products_listing(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let card = listed_product_card(&shopper, &create_simple_product(json!({})).await?, json!({}))
        .await
        .unwrap_or_default();

    assert!(card.is_object(), "The product should be listed.");
    assert_missing_key(&card, "description");
    assert_missing_key(&card, "images");
    Ok(())
}

#[laravel::test]
async fn should_read_the_wishlist_from_the_customer_guard_whichever_guard_the_request_uses_by_default(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    create!(Wishlist::factory() {
        channel_id: channel_id,
        product_id: product.id,
        customer_id: customer.id,
    })
    .await?;

    let admin = Admin::factory().create().await?;

    let card = listed_product_card(&shopper, &product, admin_session(&admin))
        .await
        .unwrap_or_default();

    assert_eq!(card["is_wishlist"], json!(true));
    assert_eq!(
        product_resource(&product, Some(customer.id)).await?["is_wishlist"],
        json!(true)
    );
    Ok(())
}

#[laravel::test]
async fn should_keep_the_fields_the_product_card_needs_in_the_listing(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let card = listed_product_card(&shopper, &create_simple_product(json!({})).await?, json!({}))
        .await
        .unwrap_or_default();

    for key in [
        "id",
        "name",
        "url_key",
        "base_image",
        "is_new",
        "is_saleable",
        "is_wishlist",
        "price_html",
        "ratings",
        "reviews",
    ] {
        assert_has_key(&card, key);
    }
    Ok(())
}

#[laravel::test]
async fn a_page_of_cards_reads_attributes_and_reviews_once_including_all_sizes(
    _app: Application,
) -> laravel::Result<()> {
    use crate::support::product::create_configurable_product;
    use app::shop::resources::product_card_resources;
    use std::sync::{Arc, Mutex};

    let first = create_simple_product(json!({})).await?;
    let multiple_sizes = create_configurable_product(&[19.0, 29.0, 39.0]).await?;
    core::load().await?;
    let reads = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&reads);
    laravel::db::listen(move |info| {
        if info.read {
            recorded.lock().unwrap().push(info.sql.clone());
        }
    });

    let single = product_card_resources(std::slice::from_ref(&first), None).await?;
    reads.lock().unwrap().clear();
    let cards = product_card_resources(&[multiple_sizes.clone(), first.clone(), first], None).await?;

    assert_eq!(cards[0]["id"], json!(multiple_sizes.id));
    assert_eq!(cards[1..], [single[0].clone(), single[0].clone()]);
    let queries = reads.lock().unwrap();
    for relation in [
        "product_attribute_values",
        "product_price_indices",
        "product_inventory_indices",
        "product_reviews",
    ] {
        assert_eq!(
            queries.iter().filter(|query| query.contains(relation)).count(),
            1,
            "{relation}"
        );
    }
    assert!(
        queries
            .iter()
            .filter(|query| query.contains("currency_exchange_rates"))
            .count()
            <= 1
    );
    Ok(())
}
