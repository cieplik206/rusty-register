//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/StaleShippingRateTest.php`.

use app::models::checkout::Cart;
use app::models::product::Product;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{cart_items, current_cart};
use crate::support::product::create_simple_product;
use crate::support::shop::Shopper;
use crate::support::{merge, route};

/// `cartShippedWithFlatRate($product)`: one unit of the product in the cart, shipped to a US
/// address by flat rate, and the cart.
async fn cart_shipped_with_flat_rate(shopper: &Shopper, product: &Product) -> laravel::Result<Cart> {
    shopper
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({ "product_id": product.id, "quantity": 1 }),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": merge(shopper.storefront_address(json!({})), json!({ "use_for_shipping": true })),
            }),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "flatrate_flatrate" }),
        )
        .await
        .assert_ok();

    current_cart(shopper).await
}

// A Chosen Shipping Rate Does Not Survive A Changed Cart

#[laravel::test]
async fn should_replace_the_chosen_shipping_rate_when_the_quantity_changes(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart = cart_shipped_with_flat_rate(&shopper, &product).await?;

    let old = cart.selected_shipping_rate().await?.unwrap();

    let first_item_id = cart_items(&cart).await?[0].id;

    shopper
        .put_json(
            route("shop.api.checkout.cart.update"),
            json!({ "qty": { first_item_id.to_string(): 100 } }),
        )
        .await
        .assert_ok();

    let saved = current_cart(&shopper).await?;
    let fresh = saved.selected_shipping_rate().await?.unwrap();
    assert_ne!(fresh.id, old.id);
    assert_eq!(fresh.price, Some(1000.0));
    assert_eq!(saved.shipping_amount_incl_tax.to_f64(), Some(1000.0));
    Ok(())
}

#[laravel::test]
async fn should_replace_the_chosen_shipping_rate_when_an_item_is_moved_to_the_wishlist(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({ "product_id": create_simple_product(json!({})).await?.id, "quantity": 1 }),
        )
        .await
        .assert_ok();

    let cart = cart_shipped_with_flat_rate(&shopper, &create_simple_product(json!({})).await?).await?;

    let items = cart_items(&cart).await?;

    let old = cart.selected_shipping_rate().await?.unwrap();
    assert_eq!(items.len(), 2);

    shopper.cart_facade().await?.move_to_wishlist(items[0].id, 1).await?;

    let saved = current_cart(&shopper).await?;
    let fresh = saved.selected_shipping_rate().await?.unwrap();
    assert_ne!(fresh.id, old.id);
    assert_eq!(fresh.price, Some(10.0));
    assert_eq!(saved.shipping_amount_incl_tax.to_f64(), Some(10.0));
    Ok(())
}

#[laravel::test]
async fn should_replace_the_chosen_shipping_rate_when_another_product_is_added(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart = cart_shipped_with_flat_rate(&shopper, &product).await?;
    let old = cart.selected_shipping_rate().await?.unwrap();
    shopper
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({ "product_id": create_simple_product(json!({})).await?.id, "quantity": 1 }),
        )
        .await
        .assert_ok();

    let saved = current_cart(&shopper).await?;
    let fresh = saved.selected_shipping_rate().await?.unwrap();
    assert_ne!(fresh.id, old.id);
    assert_eq!(fresh.price, Some(20.0));
    assert_eq!(saved.shipping_amount_incl_tax.to_f64(), Some(20.0));
    Ok(())
}

#[laravel::test]
async fn quantity_change_quotes_the_saved_method_in_the_first_response(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({"price": {"float_value": 40}})).await?;
    let cart = cart_shipped_with_flat_rate(&shopper, &product).await?;
    assert!(cart.shipping_address().first().await?.is_some());
    let old = cart.selected_shipping_rate().await?.unwrap();
    assert_eq!(old.price, Some(10.0));
    let item = &cart_items(&cart).await?[0];

    let response = shopper
        .put_json(
            route("shop.api.checkout.cart.update"),
            json!({"qty": {item.id.to_string(): 2}}),
        )
        .await;
    response
        .assert_ok()
        .assert_json_path("data.shipping_method", "flatrate_flatrate")
        .assert_json_path("data.shipping_amount_incl_tax", 20.0)
        .assert_json_path("data.grand_total", 100.0);

    let saved = current_cart(&shopper).await?;
    let rate = saved.selected_shipping_rate().await?.unwrap();
    assert_ne!(rate.id, old.id);
    assert_eq!(rate.price, Some(20.0));
    assert_eq!(saved.grand_total.unwrap().to_f64(), Some(100.0));
    Ok(())
}

#[laravel::test]
async fn preview_reprices_without_overwriting_the_choice_and_refuses_a_disabled_method(
    app: Application,
) -> laravel::Result<()> {
    use crate::support::set_config;
    let shopper = Shopper::new(&app);
    let cart = cart_shipped_with_flat_rate(&shopper, &create_simple_product(json!({})).await?).await?;
    let original = cart.selected_shipping_rate().await?.unwrap();
    set_config(&[("sales.carriers.flatrate.default_rate", json!("18"))]).await?;
    shopper
        .get_json(route("shop.checkout.onepage.summary"))
        .await
        .assert_ok()
        .assert_json_path("data.shipping_amount_incl_tax", 18.0);
    assert_eq!(cart.selected_shipping_rate().await?.unwrap().id, original.id);
    set_config(&[("sales.carriers.flatrate.active", json!("0"))]).await?;
    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.delivery_state", "unavailable")
        .assert_json_path("data.charge_is_current", false)
        .assert_json_path("data.shipping_charge", json!(null))
        .assert_json_path("data.suggested_method", "free_free");
    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({"shipping_method":"flatrate_flatrate"}),
        )
        .await
        .assert_status(403);
    Ok(())
}

struct Pickup;

use app::shipping::{
    ShippingMethod,
    carriers::Carrier,
    registry::{CarrierFuture, DeliverySelection, ShippingCarrier},
};

impl ShippingCarrier for Pickup {
    fn code(&self) -> &str {
        "pickup"
    }
    fn listing(&self) -> CarrierFuture<'_, Option<ShippingMethod>> {
        Box::pin(async {
            Ok(Some(ShippingMethod {
                code: "pickup".into(),
                method: "pickup_pickup".into(),
                method_title: "Pickup".into(),
                description: None,
            }))
        })
    }
    fn calculate<'a>(
        &'a self,
        _: &'a app::checkout::cart::Cart,
    ) -> CarrierFuture<'a, Option<app::models::checkout::CartShippingRate>> {
        Box::pin(async { Ok(Some(Carrier::new("pickup").rate().await?)) })
    }
    fn selection(&self, method: &str, data: &serde_json::Value) -> Option<DeliverySelection> {
        (method == "pickup_pickup").then(|| DeliverySelection {
            key: "pickup",
            field: "location",
            message: "Select an open location.".into(),
            id: data["pickup"]["id"].as_str().map(str::to_owned),
        })
    }
    fn verify_selection<'a>(&'a self, id: &'a str) -> CarrierFuture<'a, Option<serde_json::Value>> {
        Box::pin(async move { Ok(matches!(id, "A" | "B").then(|| json!({"id":id,"verified":true}))) })
    }
}

fn pickup_store() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(crate::support::payments::TestPaymentsServiceProvider);
        })
        .with_config(|config, _| app::shipping::registry::register(config, std::sync::Arc::new(Pickup)))
        .create()
}

#[laravel::test(app = pickup_store)]
async fn pickup_is_reviewed_separately_from_its_charge(app: Application) -> laravel::Result<()> {
    use laravel::model::update;
    let shopper = Shopper::new(&app);
    let id = shopper
        .prepare_cart_for_checkout(
            create_simple_product(json!({})).await?,
            json!({}),
            "pickup_pickup",
            None,
            1,
        )
        .await?;
    let mut address = Cart::find_or_fail(id).await?.shipping_address().first().await?.unwrap();
    let review = || shopper.get_json(route("shop.checkout.onepage.summary"));
    let place = |cart: &serde_json::Value| {
        shopper.post_json(
            route("shop.checkout.onepage.orders.store"),
            json!({"quote_version":cart["quote_version"]}),
        )
    };
    let missing = review().await.json()["data"].clone();
    assert_eq!(missing["charge_is_current"], true);
    assert_eq!(missing["delivery_complete"], false);
    place(&missing).await.assert_unprocessable();
    update!(address {
        additional: json!({"pickup":{"id":"A","label":"Original"}})
    })
    .await?;
    let a = review().await.json()["data"].clone();
    update!(address {
        additional: json!({"pickup":{"label":"Translated","id":"A"}})
    })
    .await?;
    assert_eq!(review().await.json()["data"]["quote_version"], a["quote_version"]);
    update!(address {
        additional: json!({"pickup":{"id":"B"}})
    })
    .await?;
    let b = review().await.json()["data"].clone();
    assert_ne!(a["quote_version"], b["quote_version"]);
    place(&a)
        .await
        .assert_status(409)
        .assert_json_path("cart.delivery_selection", "B");
    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_unprocessable();
    app.assert_database_count("orders", 0).await;
    app.assert_database_count("order_payment", 0).await;
    let order = shopper.assert_order_placed(&place(&b).await).await?;
    assert_eq!(
        order.shipping_address().first().await?.unwrap().additional,
        Some(json!({"pickup":{"id":"B","verified":true}}))
    );
    Ok(())
}
