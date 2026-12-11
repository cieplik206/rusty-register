//! Port of `packages/Webkul/Paypal/tests/Feature/PaypalStandardTest.php`.

use app::models::sales::Order;
use app::payment::paypal::standard::INTENT_KEY;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use super::with_intent;
use crate::payment_helpers::{cart_has_order, cart_session, create_cart_with_items, fresh_cart, guest_cart};
use crate::support::{route, set_config};

// Standard Redirect

#[laravel::test]
async fn should_send_a_guest_who_has_to_sign_in_back_to_checkout_instead_of_starting_a_pay_pal_payment(
    app: Application,
) -> laravel::Result<()> {
    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items("paypal_standard", guest_cart(), json!({})).await?;

    app.get(route("paypal.standard.redirect"))
        .with_session(cart_session(&cart))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.index"))
        .assert_session_missing(INTENT_KEY);
    Ok(())
}

// Standard Return

#[laravel::test]
async fn should_not_place_an_order_for_a_return_this_session_never_started_a_payment_for(
    app: Application,
) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    app.get(route("paypal.standard.success"))
        .with_session(cart_session(&cart))
        .await
        .assert_redirect_to(route("shop.checkout.cart.index"))
        .assert_session_has("error", trans("paypal::app.errors.payment-not-confirmed", &[]));

    assert!(!cart_has_order(&cart).await?);
    assert_eq!(fresh_cart(&cart).await?.is_active, Some(true));
    Ok(())
}

#[laravel::test]
async fn should_not_place_an_order_for_a_cart_the_started_payment_was_not_for(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    app.get(route("paypal.standard.success"))
        .with_session(with_intent(&cart, cart.id + 1000))
        .await
        .assert_redirect_to(route("shop.checkout.cart.index"));

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_the_order_once_the_payment_was_started_for_that_cart(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    app.get(route("paypal.standard.success"))
        .with_session(with_intent(&cart, cart.id))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_send_a_repeated_return_to_the_order_it_already_placed_rather_than_failing(
    app: Application,
) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    app.get(route("paypal.standard.success"))
        .with_session(with_intent(&cart, cart.id))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    app.get(route("paypal.standard.success"))
        .with_session(with_intent(&cart, cart.id))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    Ok(())
}
