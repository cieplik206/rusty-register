//! Port of `packages/Webkul/Stripe/tests/Feature/StripeWebhookTest.php`.

use std::time::{SystemTime, UNIX_EPOCH};

use app::models::checkout::Cart;
use app::models::sales::{Invoice, Order, OrderComment, OrderItem, OrderTransaction, Refund, RefundItem};
use app::payment::stripe::UnknownApiError;
use app::sales::refunds::{self, NewRefund, NewRefundItems};
use app::support::core;
use app::support::routes::Param;
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{FakeStripeApi, configure_stripe, fake_stripe_api};
use crate::payment_helpers::{cart_has_order, create_cart_with_items, fresh_cart, order_for_cart};
use crate::signatures::hmac_sha256_hex;
use crate::support::{assert_price, merge, route, route_with, set_config};

/// `postStripeWebhookEvent($type, $object, $secret)`: post an event to the webhook, signed the way
/// Stripe signs it with the given secret. PHP defaults the secret to `whsec_test_bagisto`.
async fn post_stripe_webhook_event(app: &Application, r#type: &str, object: Value, secret: &str) -> TestResponse {
    let payload = json!({
        "id": format!("evt_{}", laravel::str::random(14)),
        "object": "event",
        "type": r#type,
        "data": { "object": object },
    })
    .to_string();

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());

    app.post(route("stripe.webhook"))
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            format!(
                "t={timestamp},v1={}",
                hmac_sha256_hex(secret, &format!("{timestamp}.{payload}"))
            ),
        )
        .body(payload)
        .await
}

/// `paidStripeCheckoutSession($cart, $overrides)`: the checkout session Stripe reports once the
/// payment for a cart has gone through.
fn paid_stripe_checkout_session(cart: &Cart, overrides: Value) -> Value {
    merge(
        json!({
            "id": format!("cs_test_{}", cart.id),
            "object": "checkout.session",
            "payment_intent": format!("pi_test_{}", cart.id),
            "payment_status": "paid",
            "metadata": {
                "cart_id": cart.id.to_string(),
                "base_grand_total": decimal_string(&cart.base_grand_total),
            },
        }),
        overrides,
    )
}

/// `stripeCheckoutSessionList($sessions)`: the list Stripe answers a search for checkout sessions
/// with.
fn stripe_checkout_session_list(sessions: Vec<Value>) -> Value {
    json!({
        "object": "list",
        "data": sessions,
        "has_more": false,
        "url": "/v1/checkout/sessions",
    })
}

/// `placeStripeOrderByWebhook()`: place an order through the webhook for a new cart paid with
/// Stripe.
async fn place_stripe_order_by_webhook(app: &Application) -> laravel::Result<Order> {
    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok();

    let mut order = order_for_cart(&cart)
        .await?
        .ok_or_else(|| laravel::Error::msg("No order was placed for the cart."))?;
    order.load(Order::items).await?;
    Ok(order)
}

/// `refundedStripeCharge($order, $refunded)`: the charge Stripe reports once some or all of an
/// order's payment is refunded.
async fn refunded_stripe_charge(order: &Order, refunded: f64) -> laravel::Result<Value> {
    let unit = minor_unit().await?;
    let base_grand_total = amount(&order.base_grand_total);

    Ok(json!({
        "id": format!("ch_test_{}", order.id),
        "object": "charge",
        "payment_intent": format!("pi_test_{}", order.cart_id.unwrap_or_default()),
        "currency": order.base_currency_code.as_deref().unwrap_or_default().to_lowercase(),
        "amount": (base_grand_total * unit).round() as i64,
        "amount_refunded": (refunded * unit).round() as i64,
        "refunded": round2(refunded) >= round2(base_grand_total),
    }))
}

/// `10 ** (core()->getBaseCurrency()->decimal ?? 2)`.
async fn minor_unit() -> laravel::Result<f64> {
    let decimal = core::load()
        .await?
        .base_currency()
        .map_or(2, |currency| currency.decimal);

    Ok(10f64.powi(decimal as i32))
}

/// `beforeEach`: Stripe configured with a webhook signing secret, and searches for checkout
/// sessions answered with none.
async fn before_each() -> laravel::Result<FakeStripeApi> {
    configure_stripe().await?;

    set_config(&[(
        "sales.payment_methods.stripe.webhook_test_secret",
        json!("whsec_test_bagisto"),
    )])
    .await?;

    Ok(fake_stripe_api(vec![(
        "GET /v1/checkout/sessions",
        200,
        stripe_checkout_session_list(vec![]),
    )]))
}

fn amount(value: &Option<Decimal>) -> f64 {
    value.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0)
}

/// `(string) $cart->base_grand_total`, the decimal column as PHP reads it.
fn decimal_string(value: &Option<Decimal>) -> String {
    value.as_ref().map(ToString::to_string).unwrap_or_default()
}

/// `round($amount, 2)`.
fn round2(amount: f64) -> f64 {
    (amount * 100.0).round() / 100.0
}

async fn refresh(order: &mut Order) -> laravel::Result<()> {
    order.refresh().await?;
    order.load(Order::items).await?;
    Ok(())
}

async fn refunds_of(order: &Order) -> laravel::Result<u64> {
    Refund::query().filter(Refund::order_id.eq(order.id)).count().await
}

async fn refund_items_of(refund: &Refund) -> laravel::Result<Vec<RefundItem>> {
    RefundItem::query()
        .filter(RefundItem::refund_id.eq(refund.id))
        .get()
        .await
}

async fn comments_of(order: &Order) -> laravel::Result<Vec<String>> {
    OrderComment::query()
        .filter(OrderComment::order_id.eq(order.id))
        .order_by(OrderComment::id)
        .pluck(OrderComment::comment)
        .await
}

// Signatures

#[laravel::test]
async fn should_refuse_an_event_stripe_did_not_sign_with_the_configured_secret(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_someone_else",
    )
    .await
    .assert_bad_request();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_event_without_a_signature(app: Application) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    app.post(route("stripe.webhook"))
        .header("content-type", "application/json")
        .body(
            json!({
                "id": "evt_test_unsigned",
                "object": "event",
                "type": "checkout.session.completed",
                "data": { "object": paid_stripe_checkout_session(&cart, json!({})) },
            })
            .to_string(),
        )
        .await
        .assert_bad_request()
        .assert_json_path("status", "invalid_signature");

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_every_event_while_no_signing_secret_is_set(app: Application) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    set_config(&[("sales.payment_methods.stripe.webhook_test_secret", json!(""))]).await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "",
    )
    .await
    .assert_bad_request();

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_acknowledge_an_event_it_has_nothing_to_do_for(app: Application) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    post_stripe_webhook_event(
        &app,
        "payment_intent.created",
        json!({ "id": "pi_test_ignored", "object": "payment_intent" }),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "ignored");
    Ok(())
}

// Checkout Sessions

#[laravel::test]
async fn should_place_the_order_for_a_paid_checkout_the_customer_never_came_back_from(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_placed");

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_eq!(
        Invoice::query().filter(Invoice::order_id.eq(order.id)).count().await?,
        1
    );
    assert_eq!(
        OrderTransaction::query()
            .filter(OrderTransaction::transaction_id.eq(format!("pi_test_{}", cart.id)))
            .value(OrderTransaction::order_id)
            .await?,
        Some(order.id)
    );
    assert_eq!(fresh_cart(&cart).await?.is_active, Some(false));
    Ok(())
}

#[laravel::test]
async fn should_place_one_order_however_often_stripe_and_the_customer_report_the_payment(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok();

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_placed");

    // `retrieveCheckoutSession` mocked to answer the paid session: Stripe answers it instead,
    // and still finds no session by payment intent, as the `beforeEach` fake did.
    let _session = fake_stripe_api(vec![
        ("GET /v1/checkout/sessions", 200, stripe_checkout_session_list(vec![])),
        (
            &format!("GET /v1/checkout/sessions/cs_test_{}", cart.id),
            200,
            json!({
                "id": format!("cs_test_{}", cart.id),
                "object": "checkout.session",
                "payment_intent": format!("pi_test_{}", cart.id),
                "payment_status": "paid",
                "metadata": { "cart_id": cart.id },
            }),
        ),
    ]);

    let order_id = order_for_cart(&cart).await?.map(|order| order.id);

    app.get(route_with(
        "stripe.payment.success",
        vec![Param::Named("session_id".into(), format!("cs_test_{}", cart.id))],
    ))
    .await
    .assert_redirect_to(route("shop.checkout.onepage.success"))
    .assert_session_has("order_id", order_id);

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_place_the_order_for_a_delayed_payment_once_stripe_reports_it_succeeded(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.async_payment_succeeded",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_placed");

    assert_eq!(
        order_for_cart(&cart).await?.and_then(|order| order.status),
        Some(Order::STATUS_PROCESSING.to_owned())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_place_an_order_for_a_cart_that_changed_after_the_payment_started(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let changed_total = amount(&cart.base_grand_total) - 1.0;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(
            &cart,
            json!({
                "metadata": {
                    "cart_id": cart.id.to_string(),
                    "base_grand_total": app::support::php::float_to_string(changed_total),
                },
            }),
        ),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_not_placed");

    assert!(!cart_has_order(&cart).await?);
    assert_eq!(fresh_cart(&cart).await?.is_active, Some(true));
    Ok(())
}

#[laravel::test]
async fn should_not_place_an_order_for_a_checkout_whose_payment_has_not_gone_through(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({ "payment_status": "unpaid" })),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "payment_not_confirmed");

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

// Buy Now Checkouts

#[laravel::test]
async fn should_place_the_order_for_a_paid_buy_now_checkout_on_its_isolated_inactive_cart(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({ "is_active": 0, "is_buy_now": 1 }), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_placed");

    assert!(cart_has_order(&cart).await?);
    Ok(())
}

#[laravel::test]
async fn should_still_refuse_a_paid_checkout_on_a_cart_deactivated_for_any_reason_other_than_buy_now(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({ "is_active": 0 }), json!({})).await?;

    post_stripe_webhook_event(
        &app,
        "checkout.session.completed",
        paid_stripe_checkout_session(&cart, json!({})),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_not_placed");

    assert!(!cart_has_order(&cart).await?);
    Ok(())
}

// Refunds

#[laravel::test]
async fn should_record_a_partial_refund_made_in_stripe_once_however_often_stripe_reports_it(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let mut order = place_stripe_order_by_webhook(&app).await?;

    let half = round2(amount(&order.base_grand_total) / 2.0);

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        refunded_stripe_charge(&order, half).await?,
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "refund_recorded");

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        refunded_stripe_charge(&order, half).await?,
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "refund_already_recorded");

    refresh(&mut order).await?;

    assert_eq!(refunds_of(&order).await?, 1);
    assert_price(half, amount(&order.base_grand_total_refunded), None);
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_eq!(
        OrderComment::query()
            .filter(OrderComment::order_id.eq(order.id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_refund_the_items_and_close_the_order_once_stripe_refunds_the_whole_payment(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let mut order = place_stripe_order_by_webhook(&app).await?;

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        refunded_stripe_charge(&order, amount(&order.base_grand_total)).await?,
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "refund_recorded");

    refresh(&mut order).await?;

    let refund = Refund::query().filter(Refund::order_id.eq(order.id)).sole().await?;

    assert_price(
        amount(&order.base_grand_total),
        amount(&order.base_grand_total_refunded),
        None,
    );
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_CLOSED));
    assert!(
        order
            .items
            .iter()
            .all(|item: &OrderItem| item.qty_refunded == item.qty_ordered)
    );
    assert_eq!(refund_items_of(&refund).await?.len(), order.items.len());
    assert_price(amount(&order.base_grand_total), amount(&refund.base_grand_total), None);
    Ok(())
}

#[laravel::test]
async fn should_refund_the_remaining_items_once_stripe_refunds_the_rest_of_a_partly_refunded_payment(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let mut order = place_stripe_order_by_webhook(&app).await?;

    let half = round2(amount(&order.base_grand_total) / 2.0);

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        refunded_stripe_charge(&order, half).await?,
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "refund_recorded");

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        refunded_stripe_charge(&order, amount(&order.base_grand_total)).await?,
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "refund_recorded");

    refresh(&mut order).await?;

    let last_refund = Refund::query()
        .filter(Refund::order_id.eq(order.id))
        .latest(Refund::id)
        .first()
        .await?
        .expect("a refund was recorded");

    assert_eq!(refunds_of(&order).await?, 2);
    assert_price(
        amount(&order.base_grand_total),
        amount(&order.base_grand_total_refunded),
        None,
    );
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_CLOSED));
    assert!(!refund_items_of(&last_refund).await?.is_empty());
    assert_price(
        amount(&order.base_grand_total) - half,
        amount(&last_refund.base_grand_total),
        None,
    );
    Ok(())
}

#[laravel::test]
async fn should_not_record_again_a_refund_the_merchant_already_entered_in_bagisto(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let order = place_stripe_order_by_webhook(&app).await?;

    let refund_amount = round2(amount(&order.base_grand_total) / 2.0);

    refunds::create(NewRefund {
        order_id: order.id,
        refund: NewRefundItems {
            items: vec![],
            shipping: 0.0,
            adjustment_refund: refund_amount,
            adjustment_fee: 0.0,
        },
    })
    .await?;

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        refunded_stripe_charge(&order, refund_amount).await?,
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "refund_already_recorded");

    assert_eq!(refunds_of(&order).await?, 1);
    Ok(())
}

#[laravel::test]
async fn should_place_the_order_first_when_a_refund_arrives_before_it(app: Application) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions",
        200,
        stripe_checkout_session_list(vec![paid_stripe_checkout_session(&cart, json!({}))]),
    )]);

    let unit = minor_unit().await?;

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        json!({
            "id": "ch_test_early",
            "object": "charge",
            "payment_intent": format!("pi_test_{}", cart.id),
            "currency": cart.base_currency_code.as_deref().unwrap_or_default().to_lowercase(),
            "amount": (amount(&cart.base_grand_total) * unit).round() as i64,
            "amount_refunded": unit as i64,
            "refunded": false,
        }),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "refund_recorded");

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    assert_price(1.0, amount(&order.base_grand_total_refunded), None);

    // `toMatchArray`: the search carries the payment intent, whatever else it carries.
    assert_eq!(
        client.requests_to("GET", "/v1/checkout/sessions")[0].params["payment_intent"],
        json!(format!("pi_test_{}", cart.id))
    );
    Ok(())
}

// Disputes

#[laravel::test]
async fn should_note_on_the_order_when_a_dispute_opens_and_when_it_closes_once_each(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let order = place_stripe_order_by_webhook(&app).await?;

    let dispute = json!({
        "id": format!("dp_test_{}", order.id),
        "object": "dispute",
        "payment_intent": format!("pi_test_{}", order.cart_id.unwrap_or_default()),
        "amount": 1000,
        "currency": order.base_currency_code.as_deref().unwrap_or_default().to_lowercase(),
        "reason": "product_not_received",
        "status": "needs_response",
    });

    post_stripe_webhook_event(&app, "charge.dispute.created", dispute.clone(), "whsec_test_bagisto")
        .await
        .assert_json_path("status", "dispute_recorded");

    post_stripe_webhook_event(&app, "charge.dispute.created", dispute.clone(), "whsec_test_bagisto")
        .await
        .assert_json_path("status", "dispute_already_recorded");

    post_stripe_webhook_event(
        &app,
        "charge.dispute.closed",
        merge(dispute, json!({ "status": "won" })),
        "whsec_test_bagisto",
    )
    .await
    .assert_json_path("status", "dispute_recorded");

    let comments = comments_of(&order).await?;

    assert_eq!(comments.len(), 2);
    assert!(
        comments[0].contains("product not received"),
        "the first comment `{}` does not mention the reason",
        comments[0]
    );
    assert!(
        comments[1].contains("won"),
        "the last comment `{}` does not mention the outcome",
        comments[1]
    );
    Ok(())
}

#[laravel::test]
async fn should_place_the_order_first_when_a_dispute_arrives_before_it(app: Application) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let _client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions",
        200,
        stripe_checkout_session_list(vec![paid_stripe_checkout_session(&cart, json!({}))]),
    )]);

    post_stripe_webhook_event(
        &app,
        "charge.dispute.created",
        json!({
            "id": "dp_test_early",
            "object": "dispute",
            "payment_intent": format!("pi_test_{}", cart.id),
            "amount": 1000,
            "currency": cart.base_currency_code.as_deref().unwrap_or_default().to_lowercase(),
            "reason": "fraudulent",
            "status": "needs_response",
        }),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "dispute_recorded");

    let order = order_for_cart(&cart).await?.expect("an order was placed for the cart");

    let comment = OrderComment::query()
        .filter(OrderComment::order_id.eq(order.id))
        .value(OrderComment::comment)
        .await?
        .unwrap_or_default();
    assert!(
        comment.contains("fraudulent"),
        "the comment `{comment}` does not mention the reason"
    );
    Ok(())
}

// Unhandled Payments

#[laravel::test]
async fn should_ask_stripe_to_send_an_event_again_when_stripe_cannot_be_reached_to_handle_it(
    app: Application,
) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    let _client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions",
        500,
        json!({ "error": { "type": "api_error", "message": "Unavailable." } }),
    )]);

    post_stripe_webhook_event(
        &app,
        "charge.dispute.created",
        json!({
            "id": "dp_test_unreachable",
            "object": "dispute",
            "payment_intent": "pi_test_unreachable",
            "amount": 1000,
            "currency": "usd",
            "reason": "fraudulent",
            "status": "needs_response",
        }),
        "whsec_test_bagisto",
    )
    .await
    .assert_server_error()
    .assert_json_path("status", "error")
    .assert_reported::<UnknownApiError>();
    Ok(())
}

#[laravel::test]
async fn should_leave_alone_an_event_about_a_payment_the_store_did_not_take(app: Application) -> laravel::Result<()> {
    let _stripe = before_each().await?;

    post_stripe_webhook_event(
        &app,
        "charge.refunded",
        json!({
            "id": "ch_test_elsewhere",
            "object": "charge",
            "payment_intent": "pi_test_elsewhere",
            "currency": "usd",
            "amount": 1000,
            "amount_refunded": 1000,
            "refunded": true,
        }),
        "whsec_test_bagisto",
    )
    .await
    .assert_ok()
    .assert_json_path("status", "order_not_found");
    Ok(())
}
