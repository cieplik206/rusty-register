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
async fn should_drop_the_chosen_shipping_rate_when_the_quantity_changes(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart = cart_shipped_with_flat_rate(&shopper, &product).await?;

    assert!(cart.selected_shipping_rate().await?.is_some());

    let first_item_id = cart_items(&cart).await?[0].id;

    shopper
        .put_json(
            route("shop.api.checkout.cart.update"),
            json!({ "qty": { first_item_id.to_string(): 100 } }),
        )
        .await
        .assert_ok();

    assert!(current_cart(&shopper).await?.selected_shipping_rate().await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_drop_the_chosen_shipping_rate_when_an_item_is_moved_to_the_wishlist(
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

    assert!(cart.selected_shipping_rate().await?.is_some());
    assert_eq!(items.len(), 2);

    shopper.cart_facade().await?.move_to_wishlist(items[0].id, 1).await?;

    assert!(current_cart(&shopper).await?.selected_shipping_rate().await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_drop_the_chosen_shipping_rate_when_another_product_is_added(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    assert!(
        cart_shipped_with_flat_rate(&shopper, &product)
            .await?
            .selected_shipping_rate()
            .await?
            .is_some()
    );

    shopper
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({ "product_id": create_simple_product(json!({})).await?.id, "quantity": 1 }),
        )
        .await
        .assert_ok();

    assert!(current_cart(&shopper).await?.selected_shipping_rate().await?.is_none());
    Ok(())
}
