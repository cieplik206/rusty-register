//! Port of `packages/Webkul/Stripe/tests/Feature/StripePaymentTest.php`.

use app::checkout::cart::buy_now_token;
use app::models::sales::{Invoice, OrderTransaction};
use app::support::routes::Param;
use laravel::testing::prelude::*;

use super::{configure_stripe, fake_stripe_api};
use crate::payment_helpers::{cart_session, create_cart_with_items, fresh_cart, guest_cart, order_for_cart};
use crate::support::{route, route_with, set_config};

fn success_url(session_id: &str) -> String {
    route_with(
        "stripe.payment.success",
        vec![Param::Named("session_id".into(), session_id.into())],
    )
}

// Redirect

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_stripe_credentials_are_invalid(app: Application) -> laravel::Result<()> {
    configure_stripe().await?;

    set_config(&[
        ("sales.payment_methods.stripe.api_test_key", json!("")),
        ("sales.payment_methods.stripe.api_test_publishable_key", json!("")),
    ])
    .await?;

    let response = app.get(route("stripe.standard.redirect")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_cart_is_not_found(app: Application) -> laravel::Result<()> {
    configure_stripe().await?;

    // `Cart::shouldReceive('getCart')->andReturn(null)`: a guest whose session holds no cart.
    let response = app.get(route("stripe.standard.redirect")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_who_has_to_sign_in_back_to_checkout_instead_of_starting_a_stripe_session(
    app: Application,
) -> laravel::Result<()> {
    configure_stripe().await?;

    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items("stripe", guest_cart(), json!({})).await?;

    let client = fake_stripe_api(vec![]);

    let token = buy_now_token(cart.id)?;

    let response = app
        .get(route_with(
            "stripe.standard.redirect",
            vec![Param::Named("buy_now".into(), token.clone())],
        ))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route_with(
        "shop.checkout.onepage.index",
        vec![Param::Named("buy_now".into(), token)],
    ));

    assert!(client.requests_to("POST", "/v1/checkout/sessions").is_empty());
    Ok(())
}

// Payment Callbacks

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_session_id_is_missing_on_the_success_callback(
    app: Application,
) -> laravel::Result<()> {
    configure_stripe().await?;

    let response = app.get(route("stripe.payment.success")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_stripe_session_is_invalid_or_not_found(
    app: Application,
) -> laravel::Result<()> {
    configure_stripe().await?;

    // `retrieveCheckoutSession('invalid_session')` mocked to return `false`: Stripe knows no such
    // session.
    let _client = fake_stripe_api(vec![]);

    let response = app.get(success_url("invalid_session")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_show_an_error_message_when_the_payment_is_cancelled(app: Application) -> laravel::Result<()> {
    configure_stripe().await?;

    let response = app
        .get(route_with(
            "stripe.payment.cancel",
            vec![Param::Named("session_id".into(), "cs_test_123".into())],
        ))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_cart_is_already_processed(app: Application) -> laravel::Result<()> {
    configure_stripe().await?;

    let cart = create_cart_with_items(
        "stripe",
        json!({ "is_active": 0, "base_grand_total": 100.00, "grand_total": 100.00 }),
        json!({}),
    )
    .await?;

    // `retrieveCheckoutSession('cs_test_already_processed')` mocked: Stripe answers the session.
    let _client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions/cs_test_already_processed",
        200,
        json!({
            "id": "cs_test_already_processed",
            "object": "checkout.session",
            "payment_intent": "pi_test_123",
            "payment_status": "paid",
            "status": "complete",
            "metadata": { "cart_id": cart.id },
        }),
    )]);

    let response = app.get(success_url("cs_test_already_processed")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");

    let error = response
        .session("error")
        .and_then(|error| error.as_str())
        .unwrap_or_default();
    assert!(error.contains("cart"), "the error `{error}` does not mention the cart");
    Ok(())
}

#[laravel::test]
async fn should_process_the_stripe_payment_and_create_the_order_with_an_invoice(
    app: Application,
) -> laravel::Result<()> {
    configure_stripe().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    // `retrieveCheckoutSession('cs_test_success_123')` mocked: Stripe answers the session.
    let _client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions/cs_test_success_123",
        200,
        json!({
            "id": "cs_test_success_123",
            "object": "checkout.session",
            "payment_intent": "pi_test_123",
            "payment_status": "paid",
            "status": "complete",
            "metadata": { "cart_id": cart.id },
        }),
    )]);

    let response = app.get(success_url("cs_test_success_123")).await;

    response.assert_redirect_to(route("shop.checkout.onepage.success"));

    response.assert_session_present("success");

    response.assert_session_present("order_id");

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(order.status.as_deref(), Some("processing"));

    let order_transaction = OrderTransaction::query()
        .filter(OrderTransaction::transaction_id.eq("pi_test_123"))
        .first()
        .await?
        .expect("the payment was recorded as a transaction");

    assert_eq!(order_transaction.order_id, order.id);
    assert_eq!(order_transaction.status.as_deref(), Some("paid"));
    assert!(
        Invoice::query()
            .filter(Invoice::order_id.eq(order.id))
            .first()
            .await?
            .is_some()
    );
    assert_eq!(fresh_cart(&cart).await?.is_active, Some(false));
    Ok(())
}
