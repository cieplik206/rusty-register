//! Port of `packages/Webkul/Stripe/tests/Feature/StripeCheckoutTest.php`.

use app::support::php;
use app::support::routes::Param;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use super::{configure_stripe, fake_stripe_api};
use crate::payment_helpers::{cart_has_order, create_cart_with_items, fresh_cart};
use crate::support::{customer_session, route, route_with};

// Redirect

#[laravel::test]
async fn should_send_the_customer_to_stripe_to_pay_for_their_cart(app: Application) -> laravel::Result<()> {
    configure_stripe().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let client = fake_stripe_api(vec![(
        "POST /v1/checkout/sessions",
        200,
        json!({
            "id": "cs_test_redirect",
            "object": "checkout.session",
            "url": "https://checkout.stripe.com/c/pay/cs_test_redirect",
            "payment_status": "unpaid",
        }),
    )]);

    app.get(route("stripe.standard.redirect"))
        .with_session(customer_session(cart.customer_id.unwrap_or_default()))
        .await
        .assert_redirect_to("https://checkout.stripe.com/c/pay/cs_test_redirect");

    // The Stripe client sends `metadata[cart_id]` as a form field, so it arrives as a string.
    assert_eq!(
        client.requests_to("POST", "/v1/checkout/sessions")[0].params["metadata"]["cart_id"],
        json!(cart.id.to_string())
    );
    Ok(())
}

#[laravel::test]
async fn should_bring_the_customer_back_to_the_cart_when_stripe_cannot_start_the_payment(
    app: Application,
) -> laravel::Result<()> {
    configure_stripe().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let _client = fake_stripe_api(vec![(
        "POST /v1/checkout/sessions",
        400,
        json!({
            "error": {
                "type": "invalid_request_error",
                "message": "Invalid currency.",
            },
        }),
    )]);

    app.get(route("stripe.standard.redirect"))
        .with_session(customer_session(cart.customer_id.unwrap_or_default()))
        .await
        .assert_redirect_to(route("shop.checkout.cart.index"))
        .assert_session_has(
            "error",
            format!(
                "{}: Invalid currency.",
                trans("stripe::app.response.payment-failed", &[])
            ),
        );
    Ok(())
}

// Payment Callbacks

#[laravel::test]
async fn should_tell_the_customer_when_their_cart_changed_after_the_payment_started(
    app: Application,
) -> laravel::Result<()> {
    configure_stripe().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let changed_total = cart
        .base_grand_total
        .as_ref()
        .and_then(|total| total.to_f64())
        .unwrap_or(0.0)
        + 5.0;

    // `retrieveCheckoutSession` mocked to answer the session: Stripe answers it instead.
    let _client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions/cs_test_changed",
        200,
        json!({
            "id": "cs_test_changed",
            "object": "checkout.session",
            "payment_intent": "pi_test_changed",
            "payment_status": "paid",
            "metadata": {
                "cart_id": cart.id,
                "base_grand_total": php::float_to_string(changed_total),
            },
        }),
    )]);

    app.get(route_with(
        "stripe.payment.success",
        vec![Param::Named("session_id".into(), "cs_test_changed".into())],
    ))
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"))
    .assert_session_has("error", trans("stripe::app.response.cart-changed", &[]));

    assert!(!cart_has_order(&cart).await?);
    assert_eq!(fresh_cart(&cart).await?.is_active, Some(true));
    Ok(())
}
