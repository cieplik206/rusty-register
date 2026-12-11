//! Port of `packages/Webkul/Razorpay/tests/Feature/RazorpayPaymentTest.php`.

use std::sync::{Arc, Mutex, PoisonError};

use app::models::checkout::Cart;
use app::models::sales::{Invoice, OrderTransaction};
use app::support::routes::Param;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::payment_helpers::{cart_has_order, cart_session, create_cart_with_items, guest_cart, order_for_cart};
use crate::signatures::hmac_sha256_hex;
use crate::support::product::decimal;
use crate::support::{merge, route, route_with, set_config};

/// `razorpayApiStub($orderId, $currency)`: the Razorpay API as its own order and payment resource:
/// creating an order (`POST /v1/orders`) records the amount it was charged for, and fetching a
/// payment (`GET /v1/payments/{id}`) reports a capture of exactly that amount. PHP defaults the
/// currency to `INR`.
struct RazorpayApiStub {
    _http: HttpFake,
    order_amount: Arc<Mutex<Option<i64>>>,
}

impl RazorpayApiStub {
    /// `$razorpayApi->orderAmount`: the subunit amount the order was created for.
    fn order_amount(&self) -> Option<i64> {
        *self.order_amount.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn razorpay_api_stub(order_id: &str, currency: &str) -> RazorpayApiStub {
    let order_amount = Arc::new(Mutex::new(None));

    let created = Arc::clone(&order_amount);
    let created_id = order_id.to_owned();

    let fetched = Arc::clone(&order_amount);
    let fetched_id = order_id.to_owned();
    let currency = currency.to_owned();

    let http = client::fake()
        .with("api.razorpay.com/v1/orders*", move |request: &Request| {
            let data = request.data();
            let amount = integer(&data["amount"]);

            *created.lock().unwrap_or_else(PoisonError::into_inner) = amount;

            json!({
                "id": created_id,
                "amount": amount,
                "currency": data["currency"],
            })
        })
        .with("api.razorpay.com/v1/payments/*", move |request: &Request| {
            let payment_id = request.url().rsplit('/').next().unwrap_or_default().to_owned();

            json!({
                "id": payment_id,
                "order_id": fetched_id,
                "amount": *fetched.lock().unwrap_or_else(PoisonError::into_inner),
                "currency": currency,
                "status": "captured",
            })
        });

    RazorpayApiStub {
        _http: http,
        order_amount,
    }
}

/// `beforeEach`: Razorpay active in sandbox mode with a test key and secret.
async fn before_each() -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.active", json!("1")),
        ("sales.payment_methods.razorpay.sandbox", json!("1")),
        (
            "sales.payment_methods.razorpay.test_client_id",
            json!("rzp_test_fake_key"),
        ),
        (
            "sales.payment_methods.razorpay.test_client_secret",
            json!("fake_test_secret"),
        ),
    ])
    .await
}

/// `razorpayPaymentFor($cart, $overrides)`: the payment Razorpay would report for a cart paid in
/// full.
fn razorpay_payment_for(cart: &Cart, overrides: Value) -> Value {
    let total = cart.base_grand_total.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0);

    merge(
        json!({
            "order_id": "order_test123",
            "amount": (total * 100.0).round() as i64,
            "currency": "INR",
            "status": "captured",
        }),
        overrides,
    )
}

/// Razorpay answering `GET /v1/payments/{id}` with the payment: what PHP's mocked
/// `fetchPayment()` returns.
fn fake_fetch_payment(payment: Value) -> HttpFake {
    client::fake().with("api.razorpay.com/v1/payments/*", payment)
}

/// The success route's query, signed with the configured secret: what PHP's mocked
/// `verifySignature()` returning `true` stands for.
fn signed_success_query(query: Value) -> Vec<Param> {
    let query = merge(
        json!({
            "razorpay_payment_id": "pay_test123",
            "razorpay_order_id": "order_test123",
            "razorpay_signature": "test_signature",
        }),
        query,
    );

    let signature = hmac_sha256_hex(
        "fake_test_secret",
        &format!(
            "{}|{}",
            query["razorpay_order_id"].as_str().unwrap_or_default(),
            query["razorpay_payment_id"].as_str().unwrap_or_default()
        ),
    );

    params(&merge(query, json!({ "razorpay_signature": signature })))
}

fn params(query: &Value) -> Vec<Param> {
    query
        .as_object()
        .map(|query| {
            query
                .iter()
                .map(|(name, value)| Param::Named(name.clone(), value.as_str().unwrap_or_default().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// `razorpaySuccess($payment, $query)`: hit the success route, for the cart the facade holds, with
/// a signature the gateway accepts and Razorpay reporting the payment.
async fn razorpay_success(app: &Application, cart: &Cart, payment: Value, query: Value) -> TestResponse {
    let _razorpay = fake_fetch_payment(payment);

    app.get(route_with("razorpay.payment.success", signed_success_query(query)))
        .with_session(cart_session(cart))
        .await
}

fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

// Redirect

#[laravel::test]
async fn should_redirect_back_when_the_razorpay_credentials_are_invalid(app: Application) -> laravel::Result<()> {
    before_each().await?;

    set_config(&[
        ("sales.payment_methods.razorpay.test_client_id", json!("")),
        ("sales.payment_methods.razorpay.test_client_secret", json!("")),
    ])
    .await?;

    let response = app.get(route("razorpay.payment.redirect")).await;

    response.assert_redirect();

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_back_when_the_cart_is_not_found(app: Application) -> laravel::Result<()> {
    before_each().await?;

    // `Cart::shouldReceive('getCart')->andReturn(null)`: a guest whose session holds no cart.
    let response = app.get(route("razorpay.payment.redirect")).await;

    response.assert_redirect();

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_create_the_razorpay_order_and_return_the_drop_in_ui_view(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    // `createOrder()` mocked: Razorpay answers the order with it. `preparePaymentData()` builds its
    // data from the cart and that order without asking Razorpay anything, so it runs as it is.
    let _razorpay = client::fake().with(
        "api.razorpay.com/v1/orders*",
        json!({
            "id": "order_test123",
            "amount": 33415,
            "currency": "INR",
            "receipt": format!("receipt_{}", cart.id),
        }),
    );

    let response = app
        .get(route("razorpay.payment.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_ok();

    response.assert_view_is("razorpay.drop-in-ui");

    response.assert_view_present("payment");
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_who_has_to_sign_in_back_to_checkout_instead_of_creating_a_razorpay_order(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items(
        "razorpay",
        merge(json!({ "base_currency_code": "INR" }), guest_cart()),
        json!({}),
    )
    .await?;

    // `shouldNotReceive('createOrder')`: no order is created at Razorpay.
    let razorpay = client::fake();

    let response = app
        .get(route("razorpay.payment.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.onepage.index"));

    razorpay.assert_not_sent(|request| request.url().contains("api.razorpay.com/v1/orders"));
    Ok(())
}

// Payment Callback

#[laravel::test]
async fn should_process_the_razorpay_payment_and_create_the_order_with_an_invoice(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    // `verifySignature()` mocked to return `true`, `fetchPayment()` to return the payment: the
    // query carries the signature Razorpay makes, and Razorpay reports the payment.
    let _razorpay = fake_fetch_payment(razorpay_payment_for(&cart, json!({})));

    let response = app
        .get(route_with("razorpay.payment.success", signed_success_query(json!({}))))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.onepage.success"));

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(order.status.as_deref(), Some("processing"));
    assert_eq!(order.customer_id, cart.customer_id);

    let invoice = Invoice::query()
        .filter(Invoice::order_id.eq(order.id))
        .first()
        .await?
        .expect("the order was invoiced");

    assert_eq!(invoice.state.as_deref(), Some("paid"));

    let order_transaction = OrderTransaction::query()
        .filter(OrderTransaction::order_id.eq(order.id))
        .first()
        .await?
        .expect("the payment was recorded as a transaction");

    assert_eq!(order_transaction.transaction_id, "pay_test123");
    assert_eq!(order_transaction.status.as_deref(), Some("captured"));
    assert_eq!(order_transaction.r#type.as_deref(), Some("razorpay"));
    Ok(())
}

#[laravel::test]
async fn should_handle_a_payment_failure_gracefully(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let response = app
        .get(route_with(
            "razorpay.payment.success",
            params(&json!({
                "razorpay_order_id": "order_fail_123",
                "error": "payment_failed",
            })),
        ))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_signature_verification_fails(app: Application) -> laravel::Result<()> {
    before_each().await?;

    create!(Cart::factory() {
        base_grand_total: decimal(100.00),
    })
    .await?;

    // `verifySignature()` mocked to return `false`: `invalid_signature` is no signature Razorpay
    // makes.
    let response = app
        .get(route_with(
            "razorpay.payment.success",
            params(&json!({
                "razorpay_payment_id": "pay_test_456",
                "razorpay_order_id": "order_test_456",
                "razorpay_signature": "invalid_signature",
            })),
        ))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

// Payment Verification

#[laravel::test]
async fn should_refuse_a_payment_that_does_not_cover_the_cart_total(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    razorpay_success(
        &app,
        &cart,
        razorpay_payment_for(&cart, json!({ "amount": 100 })),
        json!({}),
    )
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"))
    .assert_session_present("error");

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_payment_the_gateway_has_not_taken_money_for(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    razorpay_success(
        &app,
        &cart,
        razorpay_payment_for(&cart, json!({ "status": "failed" })),
        json!({}),
    )
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"))
    .assert_session_present("error");

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_payment_belonging_to_another_razorpay_order(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    razorpay_success(
        &app,
        &cart,
        razorpay_payment_for(&cart, json!({ "order_id": "order_somebody_else" })),
        json!({}),
    )
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"))
    .assert_session_present("error");

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_payment_that_already_paid_for_an_order(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    razorpay_success(&app, &cart, razorpay_payment_for(&cart, json!({})), json!({}))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    let replay_cart = create_cart_with_items("razorpay", json!({ "base_currency_code": "INR" }), json!({})).await?;

    razorpay_success(
        &app,
        &replay_cart,
        razorpay_payment_for(&replay_cart, json!({})),
        json!({}),
    )
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"))
    .assert_session_present("error");

    assert!(!cart_has_order(&replay_cart).await?);
    Ok(())
}

// Order Amount Rounding

/// `it('should place the order when the payment matches the amount the razorpay order was created
/// for')`.
async fn place_the_order_when_the_payment_matches_the_order_amount(
    app: &Application,
    price: f64,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items(
        "razorpay",
        json!({ "base_currency_code": "INR" }),
        json!({ "price": { "float_value": price } }),
    )
    .await?;

    // `getApi()` mocked to return the stub: Razorpay itself is the stub.
    let razorpay_api = razorpay_api_stub("order_round_1", "INR");

    app.get(route("razorpay.payment.redirect"))
        .with_session(cart_session(&cart))
        .await
        .assert_ok();

    app.get(route_with(
        "razorpay.payment.success",
        params(&json!({
            "razorpay_payment_id": "pay_round_1",
            "razorpay_order_id": "order_round_1",
            "razorpay_signature": hmac_sha256_hex("fake_test_secret", "order_round_1|pay_round_1"),
        })),
    ))
    .with_session(cart_session(&cart))
    .await
    .assert_redirect_to(route("shop.checkout.onepage.success"));

    assert!(cart_has_order(&cart).await?);
    assert_eq!(razorpay_api.order_amount(), Some((price * 100.0).round() as i64));
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_place_the_order_when_the_payment_matches_the_amount_the_razorpay_order_was_created_for__19_99(
    app: Application,
) -> laravel::Result<()> {
    place_the_order_when_the_payment_matches_the_order_amount(&app, 19.99).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_place_the_order_when_the_payment_matches_the_amount_the_razorpay_order_was_created_for__156_45(
    app: Application,
) -> laravel::Result<()> {
    place_the_order_when_the_payment_matches_the_order_amount(&app, 156.45).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_place_the_order_when_the_payment_matches_the_amount_the_razorpay_order_was_created_for__1169_1(
    app: Application,
) -> laravel::Result<()> {
    place_the_order_when_the_payment_matches_the_order_amount(&app, 1169.10).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_place_the_order_when_the_payment_matches_the_amount_the_razorpay_order_was_created_for__250_0(
    app: Application,
) -> laravel::Result<()> {
    place_the_order_when_the_payment_matches_the_order_amount(&app, 250.00).await
}
