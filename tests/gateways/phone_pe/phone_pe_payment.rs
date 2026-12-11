//! Port of `packages/Webkul/PhonePe/tests/Feature/PhonePePaymentTest.php`.

use laravel::http::client::{self, HttpFake, Request};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::payment_helpers::{cart_session, create_cart_with_items, guest_cart};
use crate::support::{merge, route, set_config};

/// PhonePe's sandbox, where `initiatePayment()` asks for an access token and then starts the
/// payment.
const SANDBOX_URL: &str = "api-preprod.phonepe.com/apis/pg-sandbox";

/// `beforeEach`: PhonePe active in sandbox mode with a merchant and client credentials.
async fn before_each() -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.phonepe.active", json!("1")),
        ("sales.payment_methods.phonepe.sandbox", json!("1")),
        ("sales.payment_methods.phonepe.merchant_id", json!("test_merchant")),
        ("sales.payment_methods.phonepe.client_id", json!("test_client_id")),
        (
            "sales.payment_methods.phonepe.client_secret",
            json!("test_client_secret"),
        ),
    ])
    .await
}

/// PhonePe answering `initiatePayment()`'s requests: an access token (made up; PHP's mock never
/// asks for one), and the payment started with the given body.
fn fake_phone_pe(payment: Value) -> HttpFake {
    client::fake()
        .with(
            &format!("{SANDBOX_URL}/v1/oauth/token"),
            json!({ "access_token": "phonepe-test-token" }),
        )
        .with(&format!("{SANDBOX_URL}/checkout/v2/pay"), payment)
}

/// The payments started at PhonePe.
fn payments_started(phone_pe: &HttpFake) -> usize {
    phone_pe
        .sent()
        .iter()
        .filter(|request: &&Request| request.url().contains("/checkout/v2/pay"))
        .count()
}

// Redirect

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_phone_pe_credentials_are_missing(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    set_config(&[
        ("sales.payment_methods.phonepe.client_id", json!("")),
        ("sales.payment_methods.phonepe.client_secret", json!("")),
    ])
    .await?;

    let response = app.get(route("phonepe.redirect")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_cart_is_not_found(app: Application) -> laravel::Result<()> {
    before_each().await?;

    // `Cart::shouldReceive('getCart')->andReturn(null)`: a guest whose session holds no cart.
    let response = app.get(route("phonepe.redirect")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_who_has_to_sign_in_back_to_checkout_instead_of_starting_a_phone_pe_payment(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items(
        "phonepe",
        merge(json!({ "base_currency_code": "INR" }), guest_cart()),
        json!({}),
    )
    .await?;

    // `shouldNotReceive('initiatePayment')`: no payment is started at PhonePe.
    let phone_pe = fake_phone_pe(json!({ "redirectUrl": "https://phonepe.test/pay/order-1" }));

    let response = app
        .get(route("phonepe.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.onepage.index"));

    assert_eq!(payments_started(&phone_pe), 0);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_cart_in_a_currency_phone_pe_does_not_settle(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("phonepe", json!({ "base_currency_code": "USD" }), json!({})).await?;

    let response = app
        .get(route("phonepe.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_send_the_shopper_to_phone_pe_once_the_payment_is_started(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("phonepe", json!({ "base_currency_code": "INR" }), json!({})).await?;

    // `initiatePayment()` mocked to return the URL, once: PhonePe starts the payment there.
    let phone_pe = fake_phone_pe(json!({ "redirectUrl": "https://phonepe.test/pay/order-1" }));

    let response = app
        .get(route("phonepe.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to("https://phonepe.test/pay/order-1");

    assert_eq!(payments_started(&phone_pe), 1);
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_phone_pe_will_not_start_the_payment(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("phonepe", json!({ "base_currency_code": "INR" }), json!({})).await?;

    // `initiatePayment()` mocked to return `null`: PhonePe answers with no URL to send the shopper
    // to.
    let _phone_pe = fake_phone_pe(json!({}));

    let response = app
        .get(route("phonepe.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}
