//! Port of `packages/Webkul/Paypal/tests/Feature/PaypalStandardIpnTest.php`.

use app::models::checkout::Cart;
use app::models::sales::{Invoice, Order, OrderTransaction};
use app::support::php;
use laravel::http::client::{self, HttpFake};
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::with_intent;
use crate::payment_helpers::{cart_has_order, create_cart_with_items, fresh_cart, order_for_cart};
use crate::support::{form_fields, merge, route, set_config};

/// `IPN_BUSINESS_ACCOUNT`: the PayPal account the store is configured to be paid into.
const IPN_BUSINESS_ACCOUNT: &str = "store@example.com";

/// `paypalIpnPayload($cart, $overrides)`: a verified Completed IPN for the cart, as PayPal posts
/// one.
fn paypal_ipn_payload(cart: &Cart, overrides: Value) -> Value {
    merge(
        json!({
            "txn_type": "web_accept",
            "txn_id": format!("TESTTXN{}", cart.id),
            "invoice": cart.id,
            "payment_status": "Completed",
            "payment_type": "instant",
            "receiver_email": IPN_BUSINESS_ACCOUNT,
            "business": IPN_BUSINESS_ACCOUNT,
            "mc_gross": cart.grand_total.as_ref().map(ToString::to_string),
            "mc_currency": cart.cart_currency_code,
        }),
        overrides,
    )
}

/// `postPaypalIpn($payload, $postback)`: post an IPN the way PayPal does, with its postback
/// answering `VERIFIED` unless told otherwise.
async fn post_paypal_ipn(app: &Application, payload: Value, postback: &str) -> TestResponse {
    let _paypal: HttpFake = client::fake().with("*paypal.com/*", client::response().body(postback.to_owned()));

    app.post(route("paypal.standard.ipn")).form(form_fields(payload)).await
}

/// `beforeEach`: the business account PayPal pays the store into.
async fn before_each() -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.paypal_standard.business_account",
        json!(IPN_BUSINESS_ACCOUNT),
    )])
    .await
}

async fn orders_for(cart: &Cart) -> laravel::Result<u64> {
    Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await
}

async fn invoices_of(order: &Order) -> laravel::Result<u64> {
    Invoice::query().filter(Invoice::order_id.eq(order.id)).count().await
}

// A Buyer Who Never Came Back

#[laravel::test]
async fn should_place_the_order_from_the_ipn_when_the_buyer_never_returned_to_the_store(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(&app, paypal_ipn_payload(&cart, json!({})), "VERIFIED")
        .await
        .assert_ok();

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_eq!(invoices_of(&order).await?, 1);
    assert_ne!(fresh_cart(&cart).await?.is_active, Some(true));

    assert_eq!(
        OrderTransaction::query()
            .filter(OrderTransaction::order_id.eq(order.id))
            .value(OrderTransaction::transaction_id)
            .await?,
        Some(format!("TESTTXN{}", cart.id))
    );
    Ok(())
}

#[laravel::test]
async fn should_place_one_order_however_many_times_paypal_retries_the_ipn(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(&app, paypal_ipn_payload(&cart, json!({})), "VERIFIED")
        .await
        .assert_ok();

    post_paypal_ipn(&app, paypal_ipn_payload(&cart, json!({})), "VERIFIED")
        .await
        .assert_ok();

    let order_id = Order::query()
        .filter(Order::cart_id.eq(cart.id as i32))
        .value(Order::id)
        .await?
        .unwrap_or_default();

    assert_eq!(orders_for(&cart).await?, 1);
    assert_eq!(
        OrderTransaction::query()
            .filter(OrderTransaction::order_id.eq(order_id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_show_the_buyer_the_order_the_ipn_placed_while_they_were_away(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(&app, paypal_ipn_payload(&cart, json!({})), "VERIFIED")
        .await
        .assert_ok();

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    app.get(route("paypal.standard.success"))
        .with_session(with_intent(&cart, cart.id))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"))
        .assert_session_has("order_id", order.id);

    assert_eq!(orders_for(&cart).await?, 1);
    Ok(())
}

// A Buyer Who Came Back First

#[laravel::test]
async fn should_settle_the_order_the_returning_buyer_placed_rather_than_placing_a_second_one(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    app.get(route("paypal.standard.success"))
        .with_session(with_intent(&cart, cart.id))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));

    post_paypal_ipn(&app, paypal_ipn_payload(&cart, json!({})), "VERIFIED")
        .await
        .assert_ok();

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(orders_for(&cart).await?, 1);
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_eq!(invoices_of(&order).await?, 1);
    Ok(())
}

// An Ipn The Store Must Not Act On

#[laravel::test]
async fn should_place_no_order_for_an_ipn_paypal_does_not_verify(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(&app, paypal_ipn_payload(&cart, json!({})), "INVALID")
        .await
        .assert_ok();

    assert!(!cart_has_order(&cart).await?);
    assert_eq!(fresh_cart(&cart).await?.is_active, Some(true));
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_the_payment_was_made_to_another_paypal_account(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(
        &app,
        paypal_ipn_payload(
            &cart,
            json!({
                "receiver_email": "someone-else@example.com",
                "business": "someone-else@example.com",
            }),
        ),
        "VERIFIED",
    )
    .await
    .assert_ok();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_the_amount_paid_is_less_than_the_cart(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    let less = cart.grand_total.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0) - 1.0;

    post_paypal_ipn(
        &app,
        paypal_ipn_payload(&cart, json!({ "mc_gross": php::float_to_string(less) })),
        "VERIFIED",
    )
    .await
    .assert_ok();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_the_amount_was_paid_in_another_currency(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(
        &app,
        paypal_ipn_payload(&cart, json!({ "mc_currency": "INR" })),
        "VERIFIED",
    )
    .await
    .assert_ok();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_for_a_payment_status_other_than_completed(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(
        &app,
        paypal_ipn_payload(&cart, json!({ "payment_status": "Pending" })),
        "VERIFIED",
    )
    .await
    .assert_ok();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_for_a_recurring_payment_notification(app: Application) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    post_paypal_ipn(
        &app,
        paypal_ipn_payload(&cart, json!({ "txn_type": "recurring_payment" })),
        "VERIFIED",
    )
    .await
    .assert_ok();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_answer_an_ipn_for_a_cart_that_no_longer_exists_rather_than_failing(
    app: Application,
) -> laravel::Result<()> {
    before_each().await?;

    let cart = create_cart_with_items("paypal_standard", json!({}), json!({})).await?;

    let payload = paypal_ipn_payload(&cart, json!({ "invoice": cart.id + 1000 }));

    post_paypal_ipn(&app, payload, "VERIFIED").await.assert_ok();

    assert!(
        !Order::query()
            .filter(Order::cart_id.eq((cart.id + 1000) as i32))
            .exists()
            .await?
    );
    Ok(())
}
