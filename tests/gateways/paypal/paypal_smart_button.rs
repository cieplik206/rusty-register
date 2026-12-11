//! Port of `packages/Webkul/Paypal/tests/Feature/PaypalSmartButtonTest.php`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use app::models::checkout::Cart;
use app::models::sales::Order;
use app::support::php;
use app::support::translator::trans;
use laravel::http::client::{self, HttpFake, Request};
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::payment_helpers::{cart_has_order, cart_session, create_cart_with_items, guest_cart};
use crate::support::{route, set_config};

/// `paypalOrder($cart, $amount, $status, $units)`: a PayPal order for the given amount, shaped the
/// way PayPal returns one. PHP defaults to the cart's grand total, `APPROVED` and one unit.
fn paypal_order(cart: &Cart, amount: Option<f64>, status: &str, units: usize) -> Value {
    let amount = amount.unwrap_or_else(|| cart.grand_total.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0));

    let unit = json!({
        "amount": {
            "value": php::number_format(amount, 2, ".", ""),
            "currency_code": cart.cart_currency_code,
        },
    });

    json!({
        "id": "PAYPAL-ORDER-1",
        "intent": "CAPTURE",
        "status": status,
        "payer": { "email_address": cart.customer_email },
        "purchase_units": vec![unit; units],
    })
}

/// `capturedPaypalOrder($order)`: the same order as PayPal reports it once the money has been
/// taken.
fn captured_paypal_order(order: &Value) -> Value {
    let mut order = order.clone();

    order["status"] = json!("COMPLETED");

    let amount = order["purchase_units"][0]["amount"].clone();
    order["purchase_units"][0]["payments"] = json!({
        "captures": [{ "id": "PAYPAL-CAPTURE-1", "amount": amount }],
    });

    order
}

/// PayPal's REST API (`/v1/oauth2/token`, `GET /v2/checkout/orders/{id}`, `POST
/// /v2/checkout/orders/{id}/capture`) answering for one order.
struct FakeSmartButton {
    http: HttpFake,
}

impl FakeSmartButton {
    /// The `captureOrder` expectation: `once()` when the fake captures, `shouldNotReceive` when it
    /// does not.
    fn assert_captured(&self, captures: bool) {
        let captures_sent = self
            .http
            .sent()
            .iter()
            .filter(|request| request.method().as_str() == "POST" && request.url().ends_with("/capture"))
            .count();

        assert_eq!(
            captures_sent,
            usize::from(captures),
            "PayPal was asked to capture the order {captures_sent} times"
        );
    }
}

/// `fakeSmartButton($order, $captures)`: PayPal answering with the given order, and reporting it
/// captured once the capture went through. The access token PayPal grants first is made up; PHP's
/// mock never asks for one.
fn fake_smart_button(order: Value, captures: bool) -> FakeSmartButton {
    let captured = Arc::new(AtomicBool::new(false));

    let http = client::fake().with("paypal.com/*", move |request: &Request| {
        let url = request.url();

        if url.contains("/v1/oauth2/token") {
            return client::response().json(json!({
                "access_token": "A21AA-test-access-token",
                "token_type": "Bearer",
                "expires_in": 32400,
            }));
        }

        if request.method().as_str() == "POST" && url.contains("/v2/checkout/orders/PAYPAL-ORDER-1/capture") {
            if captures {
                captured.store(true, Ordering::SeqCst);
            }

            return client::response().json(captured_paypal_order(&order));
        }

        if url.contains("/v2/checkout/orders/PAYPAL-ORDER-1") {
            return client::response().json(if captured.load(Ordering::SeqCst) {
                captured_paypal_order(&order)
            } else {
                order.clone()
            });
        }

        client::response().status(404)
    });

    FakeSmartButton { http }
}

/// PayPal failing to answer for the order the way PHP's mocked `getOrder()` throws: an error
/// response with the given status and body.
fn fail_smart_button(status: u16, body: &str) -> HttpFake {
    let body = body.to_owned();

    client::fake().with("paypal.com/*", move |request: &Request| {
        if request.url().contains("/v1/oauth2/token") {
            return client::response().json(json!({
                "access_token": "A21AA-test-access-token",
                "token_type": "Bearer",
                "expires_in": 32400,
            }));
        }

        client::response().status(status).body(body.clone())
    })
}

/// `captureSmartButtonOrder()`: hit the capture endpoint for a PayPal order id, for the cart the
/// facade holds.
async fn capture_smart_button_order(app: &Application, cart: &Cart) -> TestResponse {
    app.post(route("paypal.smart_button.capture_order"))
        .with_session(cart_session(cart))
        .header("accept", "application/json")
        .json(json!({ "orderData": { "orderID": "PAYPAL-ORDER-1" } }))
        .await
}

// Nothing Is Captured For An Amount That Is Not The Cart's

#[laravel::test]
async fn should_not_capture_when_pay_pal_approved_less_than_the_cart_comes_to(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    let paypal = fake_smart_button(paypal_order(&cart, Some(1.00), "APPROVED", 1), false);

    capture_smart_button_order(&app, &cart)
        .await
        .assert_forbidden()
        .assert_json_path("redirect_url", route("shop.checkout.cart.index"));

    assert!(!cart_has_order(&cart).await?);
    paypal.assert_captured(false);
    Ok(())
}

#[laravel::test]
async fn should_not_capture_an_order_the_shopper_has_not_approved(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    let paypal = fake_smart_button(paypal_order(&cart, None, "CREATED", 1), false);

    capture_smart_button_order(&app, &cart).await.assert_forbidden();

    assert!(!cart_has_order(&cart).await?);
    paypal.assert_captured(false);
    Ok(())
}

#[laravel::test]
async fn should_not_capture_an_order_carrying_more_than_one_purchase_unit(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    let paypal = fake_smart_button(paypal_order(&cart, None, "APPROVED", 2), false);

    capture_smart_button_order(&app, &cart).await.assert_forbidden();

    assert!(!cart_has_order(&cart).await?);
    paypal.assert_captured(false);
    Ok(())
}

#[laravel::test]
async fn should_not_capture_when_pay_pal_approved_another_currency(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    let mut order = paypal_order(&cart, None, "APPROVED", 1);

    order["purchase_units"][0]["amount"]["currency_code"] = json!("INR");

    let paypal = fake_smart_button(order, false);

    capture_smart_button_order(&app, &cart).await.assert_forbidden();

    assert!(!cart_has_order(&cart).await?);
    paypal.assert_captured(false);
    Ok(())
}

// Nothing Is Captured For A Guest Who Has To Sign In

#[laravel::test]
async fn should_not_capture_for_a_guest_while_guest_checkout_is_off(app: Application) -> laravel::Result<()> {
    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items("paypal_smart_button", guest_cart(), json!({})).await?;

    let paypal = fake_smart_button(paypal_order(&cart, None, "APPROVED", 1), false);

    capture_smart_button_order(&app, &cart)
        .await
        .assert_forbidden()
        .assert_json_path("redirect_url", route("shop.checkout.cart.index"));

    assert!(!cart_has_order(&cart).await?);
    paypal.assert_captured(false);
    Ok(())
}

// A Matching Approval Still Places The Order

#[laravel::test]
async fn should_capture_and_place_the_order_when_the_approved_amount_is_the_cart_total(
    app: Application,
) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    let paypal = fake_smart_button(paypal_order(&cart, None, "APPROVED", 1), true);

    capture_smart_button_order(&app, &cart)
        .await
        .assert_ok()
        .assert_json_path("success", true);

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    paypal.assert_captured(true);
    Ok(())
}

// A Failed Call Says Why

#[laravel::test]
async fn should_report_our_own_failure_message_rather_than_an_empty_body(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    // `getOrder()` mocked to throw `Exception('Please specify a payment method')`: PayPal refuses
    // with that message.
    let _paypal = fail_smart_button(400, "Please specify a payment method");

    capture_smart_button_order(&app, &cart)
        .await
        .assert_bad_request()
        .assert_json_path("message", "Please specify a payment method");
    Ok(())
}

#[laravel::test]
async fn should_pass_a_gateway_failure_through_as_the_gateway_reported_it(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    // `getOrder()` mocked to throw `Exception('{"error":"invalid_client"}')`: PayPal refuses with
    // that body.
    let _paypal = fail_smart_button(401, r#"{"error":"invalid_client"}"#);

    capture_smart_button_order(&app, &cart)
        .await
        .assert_bad_request()
        .assert_json_path("error", "invalid_client");
    Ok(())
}

#[laravel::test]
async fn should_not_leak_a_database_or_runtime_error_to_the_shopper(app: Application) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    // `getOrder()` mocked to throw `ErrorException('Undefined array key "token" in
    // /var/www/secret.php')`, an error of the store's own code: PayPal answers with a body the store
    // cannot read, carrying that message.
    let _paypal = fail_smart_button(200, r#"Undefined array key "token" in /var/www/secret.php"#);

    capture_smart_button_order(&app, &cart)
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("paypal::app.errors.something-went-wrong", &[]))
        .assert_dont_see("secret.php");
    Ok(())
}

// A Switched Off Smart Button Serves Nothing

#[laravel::test]
async fn should_not_create_or_capture_a_pay_pal_order_while_the_smart_button_is_disabled(
    app: Application,
) -> laravel::Result<()> {
    let cart = create_cart_with_items("paypal_smart_button", json!({}), json!({})).await?;

    // `CacheGeneration::bump(CoreConfigRepository::class)`: `set_config` already reloads the
    // configuration it stores.
    set_config(&[("sales.payment_methods.paypal_smart_button.active", json!(0))]).await?;

    let paypal = fake_smart_button(paypal_order(&cart, None, "APPROVED", 1), false);

    app.get(route("paypal.smart_button.create_order"))
        .with_session(cart_session(&cart))
        .await
        .assert_not_found();

    capture_smart_button_order(&app, &cart).await.assert_not_found();

    assert!(!cart_has_order(&cart).await?);
    paypal.assert_captured(false);
    Ok(())
}
