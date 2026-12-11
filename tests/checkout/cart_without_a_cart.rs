//! Port of `packages/Webkul/Checkout/tests/Feature/CartWithoutACartTest.php`.
//!
//! The `Cart` facade is `app::checkout::cart::Cart` built over a fresh session, as
//! `app(Cart::class)` is for a visitor without a cart.

use app::checkout::cart::{Cart, CartSession};
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The facade of a visitor who holds no cart.
fn cart() -> Cart {
    Cart::new(CartSession::default(), None)
}

/// `expect(fn () => Cart::$method([...]))->toThrow(Exception::class, trans('...empty-product'))`.
async fn assert_refuses_to_write_without_a_cart(method: &str) -> laravel::Result<()> {
    let cart = cart();
    let params = json!({ "billing": { "first_name": "Nobody" } });

    let error = match method {
        "updateOrCreateBillingAddress" => cart.update_or_create_billing_address(params).await.err(),
        "updateOrCreateShippingAddress" => cart.update_or_create_shipping_address(params).await.err(),
        _ => unreachable!("not a dataset method: {method}"),
    }
    .expect("a cart address was written without a cart");

    let message = format!("{error:#}");
    assert!(
        message.contains(&trans("shop::app.checkout.cart.index.empty-product", &[])),
        "{message}"
    );

    Ok(())
}

// What The Public Methods Answer Before A Cart Exists

#[laravel::test]
async fn should_hold_no_cart_to_begin_with(_app: Application) -> laravel::Result<()> {
    assert!(cart().get_cart().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn should_find_no_item_for_a_product(_app: Application) -> laravel::Result<()> {
    assert!(
        cart()
            .get_item_by_product(json!({ "product_id": 1 }), None)
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn should_take_a_coupon_code_nowhere_rather_than_fail(_app: Application) -> laravel::Result<()> {
    let cart = cart();

    let _: &Cart = cart.set_coupon_code(Some("ANYTHING")).await?;

    Ok(())
}

#[laravel::test]
async fn should_remove_a_coupon_code_without_a_cart_to_remove_it_from(_app: Application) -> laravel::Result<()> {
    let cart = cart();

    let _: &Cart = cart.remove_coupon_code().await?;

    Ok(())
}

#[laravel::test]
async fn should_move_nothing_to_the_wishlist(_app: Application) -> laravel::Result<()> {
    assert!(!cart().move_to_wishlist(1, 1).await?);

    Ok(())
}

#[laravel::test]
async fn should_measure_nothing_against_the_minimum_order(_app: Application) -> laravel::Result<()> {
    assert_eq!(cart().get_order_amount().await?, 0.0);

    Ok(())
}

#[laravel::test]
async fn should_write_no_customer_details(_app: Application) -> laravel::Result<()> {
    let cart = cart();

    cart.set_customer_personnel_details().await?;

    assert!(cart.get_cart().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn should_find_no_saved_address_to_have_filled_a_cart_address_from(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        cart()
            .customer_address_id(json!({ "billing": { "address_id": 1 } }))
            .await?,
        None
    );

    Ok(())
}

#[laravel::test]
async fn should_save_no_addresses_without_a_cart_to_save_them_against(_app: Application) -> laravel::Result<()> {
    let cart = cart();

    cart.save_addresses(json!({ "billing": { "first_name": "Nobody" } }))
        .await?;

    assert!(cart.get_cart().await?.is_none());

    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_to_write_either_cart_address_without_a_cart__dataset_the_billing_address(
    _app: Application,
) -> laravel::Result<()> {
    assert_refuses_to_write_without_a_cart("updateOrCreateBillingAddress").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_to_write_either_cart_address_without_a_cart__dataset_the_shipping_address(
    _app: Application,
) -> laravel::Result<()> {
    assert_refuses_to_write_without_a_cart("updateOrCreateShippingAddress").await
}

#[laravel::test]
async fn should_report_the_errors_of_a_cart_that_is_not_there(_app: Application) -> laravel::Result<()> {
    let errors = cart().get_errors().await?;

    assert_eq!(
        errors.keys().map(String::as_str).collect::<Vec<_>>(),
        ["error_code", "message"]
    );
    assert_eq!(
        Value::Object(errors),
        json!({
            "error_code": "CART_NOT_FOUND",
            "message": trans("shop::app.checkout.cart.index.empty-product", &[]),
        })
    );

    Ok(())
}
