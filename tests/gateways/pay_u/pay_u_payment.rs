//! Port of `packages/Webkul/PayU/tests/Feature/PayUPaymentTest.php`.

use app::models::checkout::Cart;
use app::models::customer::Customer;
use app::models::sales::{Invoice, Order, OrderTransaction};
use app::support::php;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::payment_helpers::{cart_has_order, cart_session, create_cart_with_items, guest_cart, order_for_cart};
use crate::signatures::sha512_hex;
use crate::support::product::decimal;
use crate::support::{form_fields, merge, route, set_config};

/// `beforeEach`: PayU active in sandbox mode with a merchant key and salt.
async fn before_each() -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.active", json!("1")),
        ("sales.payment_methods.payu.sandbox", json!("1")),
        ("sales.payment_methods.payu.merchant_key", json!("test_merchant_key")),
        ("sales.payment_methods.payu.merchant_salt", json!("test_merchant_salt")),
    ])
    .await
}

/// `round($cart->base_grand_total, 2)` as a form posts it.
fn rounded_total(cart: &Cart) -> String {
    let total = cart.base_grand_total.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0);

    php::float_to_string((total * 100.0).round() / 100.0)
}

/// `payuResponseFor($cart, $overrides)`: the response PayU posts back for a cart paid in full.
fn payu_response_for(cart: &Cart, overrides: Value) -> Value {
    merge(
        json!({
            "txnid": format!("PAYU_TEST_{}", cart.id),
            "mihpayid": "MIHPAY_TEST_456",
            "mode": "CC",
            "status": "success",
            "key": "test_merchant_key",
            "amount": rounded_total(cart),
            "productinfo": format!("Order #{}", cart.id),
            "firstname": cart.customer_first_name,
            "email": cart.customer_email,
            "hash": "valid_hash_value",
            "udf1": cart.id,
        }),
        overrides,
    )
}

/// The response with the hash PayU signs it with under the configured salt: what PHP's mocked
/// `verifyHash()` returning `true` stands for.
fn signed(response: Value) -> Value {
    let field = |name: &str| match &response[name] {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };

    let hash = sha512_hex(&format!(
        "test_merchant_salt|{}||||||||||{}|{}|{}|{}|{}|{}|{}",
        field("status"),
        field("udf1"),
        field("email"),
        field("firstname"),
        field("productinfo"),
        field("amount"),
        field("txnid"),
        field("key"),
    ));

    merge(response, json!({ "hash": hash }))
}

/// `payuSuccess($response)`: post a PayU response whose hash the gateway accepts.
async fn payu_success(app: &Application, response: Value) -> TestResponse {
    app.post(route("payu.success"))
        .form(form_fields(signed(response)))
        .await
}

/// `payuWebhook($response, $hashVerifies)`: post a PayU notification whose hash the gateway
/// accepts or, left as the response carries it, rejects. PHP defaults to accepting it.
async fn payu_webhook(app: &Application, response: Value, hash_verifies: bool) -> TestResponse {
    let response = if hash_verifies { signed(response) } else { response };

    app.post(route("payu.webhook")).form(form_fields(response)).await
}

// Redirect

#[laravel::test]
async fn should_redirect_back_when_the_pay_u_credentials_are_invalid(app: Application) -> laravel::Result<()> {
    before_each().await?;

    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("")),
        ("sales.payment_methods.payu.merchant_salt", json!("")),
    ])
    .await?;

    let response = app.get(route("payu.redirect")).await;

    response.assert_redirect();

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_back_when_the_cart_is_not_found(app: Application) -> laravel::Result<()> {
    before_each().await?;

    // `Cart::shouldReceive('getCart')->andReturn(null)`: a guest whose session holds no cart.
    let response = app.get(route("payu.redirect")).await;

    response.assert_redirect();

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_create_the_pay_u_payment_data_and_return_the_redirect_view(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    let response = app.get(route("payu.redirect")).with_session(cart_session(&cart)).await;

    response.assert_ok();

    response.assert_view_is("payu.checkout.redirect");

    response.assert_view_present("paymentUrl");

    response.assert_view_present("paymentData");

    let payment_data = response.view_data("paymentData").cloned().unwrap_or(Value::Null);

    assert!(payment_data.get("udf1").is_some(), "the payment data carries no `udf1`");
    assert_eq!(payment_data["udf1"], json!(cart.id));
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_cart_in_a_currency_pay_u_does_not_settle(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "JPY" }), json!({})).await?;

    let response = app.get(route("payu.redirect")).with_session(cart_session(&cart)).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_who_has_to_sign_in_back_to_checkout_instead_of_building_the_pay_u_payment(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items(
        "payu",
        merge(json!({ "base_currency_code": "INR" }), guest_cart()),
        json!({}),
    )
    .await?;

    let response = app.get(route("payu.redirect")).with_session(cart_session(&cart)).await;

    response.assert_redirect_to(route("shop.checkout.onepage.index"));
    Ok(())
}

// Payment Callbacks

#[laravel::test]
async fn should_process_the_pay_u_payment_and_create_the_order_with_an_invoice(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    let txnid = "PAYU_TEST123";

    // `verifyHash()` mocked to return `true`: the response carries the hash PayU signs it with.
    let payment_data = signed(json!({
        "txnid": txnid,
        "mihpayid": "MIHPAY_TEST_456",
        "mode": "CC",
        "status": "success",
        "key": "test_merchant_key",
        "amount": rounded_total(&cart),
        "productinfo": format!("Order #{}", cart.id),
        "firstname": cart.customer_first_name,
        "email": cart.customer_email,
        "hash": "valid_hash_value",
        "udf1": cart.id,
    }));

    let response = app.post(route("payu.success")).form(form_fields(payment_data)).await;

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

    assert_eq!(order_transaction.transaction_id, txnid);
    assert_eq!(order_transaction.status.as_deref(), Some("success"));
    assert_eq!(order_transaction.r#type.as_deref(), Some("payu"));
    Ok(())
}

#[laravel::test]
async fn should_handle_a_payment_failure_gracefully(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let customer = Customer::factory().create().await?;

    let cart = create!(Cart::factory() {
        customer_id: customer.id,
        customer_first_name: customer.first_name.clone(),
        customer_last_name: customer.last_name.clone(),
        customer_email: customer.email.clone(),
        is_guest: false,
        base_grand_total: decimal(100.00),
    })
    .await?;

    let txnid = "PAYU_FAIL_789";

    let response = app
        .post(route("payu.failure"))
        .form(form_fields(json!({
            "txnid": txnid,
            "status": "failure",
            "error": "Payment declined",
            "udf1": cart.id,
        })))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");

    assert!(order_for_cart(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_hash_verification_fails(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create!(Cart::factory() {
        base_grand_total: decimal(100.00),
    })
    .await?;

    let txnid = "PAYU_INVALID_HASH";

    // `verifyHash()` mocked to return `false`: `invalid_hash` is no hash PayU signs.
    let response = app
        .post(route("payu.success"))
        .form(form_fields(json!({
            "txnid": txnid,
            "status": "success",
            "hash": "invalid_hash",
            "udf1": cart.id,
        })))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_handle_a_payment_cancellation(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create!(Cart::factory() {
        base_grand_total: decimal(100.00),
    })
    .await?;

    let txnid = "PAYU_CANCEL_101";

    let response = app
        .post(route("payu.cancel"))
        .form(form_fields(json!({
            "txnid": txnid,
            "status": "userCancelled",
            "udf1": cart.id,
        })))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("warning");

    assert!(order_for_cart(&cart).await?.is_none());
    Ok(())
}

// Payment Verification

#[laravel::test]
async fn should_refuse_a_response_pay_u_did_not_mark_successful(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_success(&app, payu_response_for(&cart, json!({ "status": "failure" })))
        .await
        .assert_redirect_to(route("shop.checkout.cart.index"));

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_response_paying_less_than_the_cart_total(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_success(
        &app,
        payu_response_for(&cart, json!({ "amount": php::float_to_string(1.00) })),
    )
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"));

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_response_whose_transaction_already_paid_for_an_order(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_success(&app, payu_response_for(&cart, json!({})))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    let replay_cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_success(
        &app,
        payu_response_for(
            &replay_cart,
            json!({
                "txnid": format!("PAYU_TEST_{}", cart.id),
                "udf1": replay_cart.id,
            }),
        ),
    )
    .await
    .assert_redirect_to(route("shop.checkout.cart.index"));

    assert!(!cart_has_order(&replay_cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_one_order_however_many_times_pay_u_reports_the_same_payment(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let mut cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_success(&app, payu_response_for(&cart, json!({})))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    update!(cart { is_active: Some(true) }).await?;

    payu_success(&app, payu_response_for(&cart, json!({})))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    Ok(())
}

// Server To Server Notification

#[laravel::test]
async fn should_place_the_order_from_the_notification_when_the_customer_never_returns_to_the_store(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_webhook(&app, payu_response_for(&cart, json!({})), true)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "order_placed" }));

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(order.status.as_deref(), Some("processing"));

    assert!(Invoice::query().filter(Invoice::order_id.eq(order.id)).exists().await?);

    assert_eq!(
        OrderTransaction::query()
            .filter(OrderTransaction::order_id.eq(order.id))
            .value(OrderTransaction::transaction_id)
            .await?,
        Some(format!("PAYU_TEST_{}", cart.id))
    );
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_notification_whose_hash_does_not_verify(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_webhook(&app, payu_response_for(&cart, json!({})), false)
        .await
        .assert_status(400)
        .assert_json(json!({ "status": "invalid_hash" }));

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_notification_pay_u_did_not_mark_successful(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    payu_webhook(&app, payu_response_for(&cart, json!({ "status": "failure" })), true)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "order_not_placed" }));

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_no_second_order_when_the_notification_follows_the_customer_back_to_the_store(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("payu", json!({ "base_currency_code": "INR" }), json!({})).await?;

    let response = payu_response_for(&cart, json!({}));

    payu_success(&app, response.clone())
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    payu_webhook(&app, response, true)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "order_placed" }));

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    Ok(())
}
