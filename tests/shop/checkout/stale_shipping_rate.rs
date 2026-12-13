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
