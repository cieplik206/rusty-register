//! Port of `packages/Webkul/Stripe/tests/Unit/StripeApiTest.php`.

use std::time::{SystemTime, UNIX_EPOCH};

use app::models::checkout::Cart;
use app::models::core::Currency;
use app::payment::stripe::Stripe;
use app::support::core;
use app::support::translator::trans;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::payment_helpers::{create_cart_with_items, product_name};
use crate::signatures::hmac_sha256_hex;
use crate::stripe::fake_stripe_api;
use crate::support::product::decimal;
use crate::support::{route, set_config};

/// `stripeSignatureFor($payload, $secret, $timestamp)`: sign a payload the way Stripe signs a
/// webhook with the given secret, now unless told when.
fn stripe_signature_for(payload: &str, secret: &str, timestamp: Option<u64>) -> String {
    let timestamp = timestamp.unwrap_or_else(now);

    format!(
        "t={timestamp},v1={}",
        hmac_sha256_hex(secret, &format!("{timestamp}.{payload}"))
    )
}

/// `stripeSessionResponse($id, $paymentStatus)`: the checkout session Stripe answers with. PHP
/// defaults the status to `unpaid`.
fn stripe_session_response(id: &str, payment_status: &str) -> Value {
    json!({
        "id": id,
        "object": "checkout.session",
        "url": format!("https://checkout.stripe.com/c/pay/{id}"),
        "payment_status": payment_status,
        "payment_intent": format!("pi_for_{id}"),
    })
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// `beforeEach`: test mode, with a key and both webhook signing secrets.
async fn before_each() -> laravel::Result<Stripe> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        ("sales.payment_methods.stripe.api_test_key", json!("sk_test_fake_key")),
        (
            "sales.payment_methods.stripe.webhook_secret",
            json!("whsec_live_secret"),
        ),
        (
            "sales.payment_methods.stripe.webhook_test_secret",
            json!("whsec_test_secret"),
        ),
    ])
    .await?;

    Ok(Stripe)
}

/// `10 ** (core()->getBaseCurrency()->decimal ?? 2)`.
async fn minor_unit() -> laravel::Result<f64> {
    let decimal = core::load()
        .await?
        .base_currency()
        .map_or(2, |currency| currency.decimal);

    Ok(10f64.powi(decimal as i32))
}

/// `core()->getBaseCurrencyCode()`.
async fn base_currency_code() -> laravel::Result<String> {
    Ok(core::load()
        .await?
        .base_currency()
        .map(|currency| currency.code.clone())
        .unwrap_or_default())
}

fn amount(value: &Decimal) -> f64 {
    value.to_f64().unwrap_or(0.0)
}

fn optional_amount(value: &Option<Decimal>) -> f64 {
    value.as_ref().map_or(0.0, amount)
}

/// `(float) $value` of a parameter the Stripe client sent as a string.
fn number(value: &Value) -> f64 {
    value.as_str().and_then(|text| text.parse().ok()).unwrap_or(0.0)
}

/// `array_column(array_column($params['line_items'], 'price_data'), $column)`.
fn price_data_column(params: &Value, pointer: &str) -> Vec<Value> {
    params["line_items"]
        .as_array()
        .map(|line_items| {
            line_items
                .iter()
                .map(|line_item| line_item["price_data"].pointer(pointer).cloned().unwrap_or(Value::Null))
                .collect()
        })
        .unwrap_or_default()
}

fn cart_items_first_base(cart: &Cart) -> (f64, f64) {
    (amount(&cart.items[0].base_price), amount(&cart.items[0].base_total))
}

// Webhook Signatures

/// `it('should read the webhook signing secret of the mode the store runs in')`.
async fn read_the_webhook_signing_secret(sandbox: &str, secret: &str) -> laravel::Result<()> {
    let stripe = before_each().await?;

    set_config(&[("sales.payment_methods.stripe.sandbox", json!(sandbox))]).await?;

    assert_eq!(stripe.webhook_secret().await?.as_deref(), Some(secret));
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_read_the_webhook_signing_secret_of_the_mode_the_store_runs_in__dataset_test_mode(
    _app: Application,
) -> laravel::Result<()> {
    read_the_webhook_signing_secret("1", "whsec_test_secret").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_read_the_webhook_signing_secret_of_the_mode_the_store_runs_in__dataset_live_mode(
    _app: Application,
) -> laravel::Result<()> {
    read_the_webhook_signing_secret("0", "whsec_live_secret").await
}

#[laravel::test]
async fn should_read_an_event_stripe_signed_with_the_signing_secret(_app: Application) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let payload = json!({
        "id": "evt_test_signed",
        "object": "event",
        "type": "charge.refunded",
        "data": { "object": { "id": "ch_test_signed", "object": "charge" } },
    })
    .to_string();

    let event = stripe
        .construct_webhook_event(
            &payload,
            Some(&stripe_signature_for(&payload, "whsec_test_secret", None)),
        )
        .await?
        .expect("the signed event is read");

    assert_eq!(event.r#type, "charge.refunded");
    assert_eq!(event.data.object["id"], json!("ch_test_signed"));
    Ok(())
}

/// `it('should refuse an event it cannot trust')`.
async fn refuse_an_event_it_cannot_trust(case: &str) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let payload = json!({ "id": "evt_test_untrusted", "object": "event", "type": "charge.refunded" }).to_string();

    let signature = match case {
        "another secret" => stripe_signature_for(&payload, "whsec_someone_else", None),
        "a changed payload" => {
            stripe_signature_for(&payload.replace("refunded", "captured"), "whsec_test_secret", None)
        }
        "an expired signature" => stripe_signature_for(&payload, "whsec_test_secret", Some(now() - 3600)),
        "no signature" => String::new(),
        other => unreachable!("no such case: {other}"),
    };

    assert!(
        stripe
            .construct_webhook_event(&payload, Some(&signature))
            .await?
            .is_none()
    );
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_an_event_it_cannot_trust__another_secret(_app: Application) -> laravel::Result<()> {
    refuse_an_event_it_cannot_trust("another secret").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_an_event_it_cannot_trust__a_changed_payload(_app: Application) -> laravel::Result<()> {
    refuse_an_event_it_cannot_trust("a changed payload").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_an_event_it_cannot_trust__an_expired_signature(_app: Application) -> laravel::Result<()> {
    refuse_an_event_it_cannot_trust("an expired signature").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_an_event_it_cannot_trust__no_signature(_app: Application) -> laravel::Result<()> {
    refuse_an_event_it_cannot_trust("no signature").await
}

// Amounts

#[laravel::test]
async fn should_convert_an_amount_from_the_smallest_unit_of_its_currency(_app: Application) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let zero_decimal_currency = create!(Currency::factory() { decimal: 0u32 }).await?;

    assert_eq!(
        stripe.from_stripe_amount(13250, &base_currency_code().await?).await?,
        13250.0 / minor_unit().await?
    );
    assert_eq!(
        stripe
            .from_stripe_amount(1500, &zero_decimal_currency.code.to_lowercase())
            .await?,
        1500.0
    );
    assert_eq!(stripe.from_stripe_amount(1500, "zzz").await?, 15.0);
    Ok(())
}

// Checkout Sessions

#[laravel::test]
async fn should_start_a_checkout_charging_the_items_shipping_and_tax_and_noting_the_cart_and_its_total(
    _app: Application,
) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let mut cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    cart.base_shipping_amount = decimal(10.0);

    cart.base_tax_total = Some(decimal(5.0));

    let client = fake_stripe_api(vec![(
        "POST /v1/checkout/sessions",
        200,
        stripe_session_response("cs_test_started", "unpaid"),
    )]);

    let session = stripe.create_checkout_session(&cart).await?;

    let params = client.requests_to("POST", "/v1/checkout/sessions")[0].params.clone();

    let unit = minor_unit().await?;
    let (base_price, _) = cart_items_first_base(&cart);

    assert_eq!(
        session.url.as_deref(),
        Some("https://checkout.stripe.com/c/pay/cs_test_started")
    );
    assert_eq!(params["mode"], json!("payment"));
    assert!(
        params["success_url"]
            .as_str()
            .unwrap_or_default()
            .starts_with(&route("stripe.payment.success"))
    );
    assert!(
        params["cancel_url"]
            .as_str()
            .unwrap_or_default()
            .starts_with(&route("stripe.payment.cancel"))
    );
    // Sent as form fields, the cart id arrives as a string.
    assert_eq!(
        params["metadata"],
        json!({
            "cart_id": cart.id.to_string(),
            "base_grand_total": cart.base_grand_total.as_ref().map(ToString::to_string).unwrap_or_default(),
        })
    );
    assert_eq!(
        price_data_column(&params, "/unit_amount_decimal"),
        vec![
            json!(format!("{:.4}", base_price * unit)),
            json!(format!("{:.4}", 10.0 * unit)),
            json!(format!("{:.4}", 5.0 * unit)),
        ]
    );
    assert_eq!(
        price_data_column(&params, "/product_data/name"),
        vec![
            json!(product_name(&cart.items[0].product).await?),
            json!(trans("stripe::app.line-items.shipping", &[])),
            json!(trans("stripe::app.line-items.tax", &[])),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn should_charge_the_total_the_order_is_placed_at_once_the_discount_shipping_and_tax_are_counted(
    _app: Application,
) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let mut cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let (_, item_base_total) = cart_items_first_base(&cart);

    cart.base_shipping_amount = decimal(10.0);

    cart.base_tax_total = Some(decimal(5.0));

    cart.base_discount_amount = Some(decimal(((item_base_total / 2.0) * 100.0).round() / 100.0));

    cart.base_grand_total = Some(decimal(
        item_base_total + optional_amount(&cart.base_tax_total) + amount(&cart.base_shipping_amount)
            - optional_amount(&cart.base_discount_amount),
    ));

    let client = fake_stripe_api(vec![
        (
            "POST /v1/coupons",
            200,
            json!({ "id": "co_test_discount", "object": "coupon" }),
        ),
        (
            "POST /v1/checkout/sessions",
            200,
            stripe_session_response("cs_test_discounted", "unpaid"),
        ),
    ]);

    stripe.create_checkout_session(&cart).await?;

    let unit = minor_unit().await?;

    let coupon = client.requests_to("POST", "/v1/coupons")[0].params.clone();

    let params = client.requests_to("POST", "/v1/checkout/sessions")[0].params.clone();

    let charged = params["line_items"]
        .as_array()
        .map(|line_items| {
            line_items
                .iter()
                .map(|line_item| {
                    (number(&line_item["price_data"]["unit_amount_decimal"]) * number(&line_item["quantity"])).round()
                        as i64
                })
                .sum::<i64>()
        })
        .unwrap_or(0)
        - number(&coupon["amount_off"]) as i64;

    // Sent as form fields, the numbers arrive as strings.
    assert_eq!(
        coupon["amount_off"],
        json!(((optional_amount(&cart.base_discount_amount) * unit).round() as i64).to_string())
    );
    assert_eq!(coupon["currency"], json!(base_currency_code().await?.to_lowercase()));
    assert_eq!(coupon["max_redemptions"], json!("1"));
    assert_eq!(params["discounts"], json!([{ "coupon": "co_test_discount" }]));
    assert_eq!(charged, (optional_amount(&cart.base_grand_total) * unit).round() as i64);
    Ok(())
}

#[laravel::test]
async fn should_charge_a_price_the_cart_holds_to_four_decimals_without_losing_a_unit_to_rounding(
    _app: Application,
) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let mut cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    cart.items[0].quantity = 3;

    cart.items[0].base_price = decimal(83.3333);

    cart.items[0].base_total = decimal(250.0);

    cart.base_grand_total = Some(cart.items[0].base_total.clone());

    let client = fake_stripe_api(vec![(
        "POST /v1/checkout/sessions",
        200,
        stripe_session_response("cs_test_fractional", "unpaid"),
    )]);

    stripe.create_checkout_session(&cart).await?;

    let line_item = client.requests_to("POST", "/v1/checkout/sessions")[0].params["line_items"][0].clone();

    let unit = minor_unit().await?;

    assert_eq!(
        (number(&line_item["price_data"]["unit_amount_decimal"]) * number(&line_item["quantity"])).round() as i64,
        (optional_amount(&cart.base_grand_total) * unit).round() as i64
    );
    Ok(())
}

#[laravel::test]
async fn should_price_every_line_at_a_whole_minor_unit_so_stripe_accepts_a_fractional_tax_total(
    _app: Application,
) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let mut cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    cart.base_shipping_amount = decimal(4.99);

    cart.base_tax_total = Some(decimal(30.5976));

    let client = fake_stripe_api(vec![(
        "POST /v1/checkout/sessions",
        200,
        stripe_session_response("cs_test_whole_units", "unpaid"),
    )]);

    stripe.create_checkout_session(&cart).await?;

    let params = client.requests_to("POST", "/v1/checkout/sessions")[0].params.clone();

    for line_item in params["line_items"].as_array().cloned().unwrap_or_default() {
        let amount = number(&line_item["price_data"]["unit_amount_decimal"]);

        assert_eq!(amount, amount.round());
    }
    Ok(())
}

#[laravel::test]
async fn should_start_a_checkout_with_no_discount_when_the_cart_carries_none(_app: Application) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let cart = create_cart_with_items("stripe", json!({}), json!({})).await?;

    let client = fake_stripe_api(vec![(
        "POST /v1/checkout/sessions",
        200,
        stripe_session_response("cs_test_undiscounted", "unpaid"),
    )]);

    stripe.create_checkout_session(&cart).await?;

    assert!(client.requests_to("POST", "/v1/coupons").is_empty());
    assert!(
        client.requests_to("POST", "/v1/checkout/sessions")[0]
            .params
            .get("discounts")
            .is_none()
    );
    Ok(())
}

#[laravel::test]
async fn should_hand_back_a_checkout_session_only_once_it_is_paid(_app: Application) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let _client = fake_stripe_api(vec![
        (
            "GET /v1/checkout/sessions/cs_test_paid",
            200,
            stripe_session_response("cs_test_paid", "paid"),
        ),
        (
            "GET /v1/checkout/sessions/cs_test_unpaid",
            200,
            stripe_session_response("cs_test_unpaid", "unpaid"),
        ),
    ]);

    assert_eq!(
        stripe
            .retrieve_checkout_session("cs_test_paid")
            .await?
            .map(|session| session.id),
        Some("cs_test_paid".to_owned())
    );
    assert!(stripe.retrieve_checkout_session("cs_test_unpaid").await?.is_none());
    assert!(stripe.retrieve_checkout_session("cs_test_missing").await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_find_the_checkout_session_a_payment_intent_was_taken_through(_app: Application) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions",
        200,
        json!({
            "object": "list",
            "data": [stripe_session_response("cs_test_found", "paid")],
            "has_more": false,
            "url": "/v1/checkout/sessions",
        }),
    )]);

    assert_eq!(
        stripe
            .find_checkout_session("pi_test_found")
            .await?
            .map(|session| session.id),
        Some("cs_test_found".to_owned())
    );
    // Sent as a query string, the limit arrives as a string.
    assert_eq!(
        client.requests_to("GET", "/v1/checkout/sessions")[0].params,
        json!({ "payment_intent": "pi_test_found", "limit": "1" })
    );
    Ok(())
}

#[laravel::test]
async fn should_find_no_checkout_session_for_a_payment_no_checkout_took(_app: Application) -> laravel::Result<()> {
    let stripe = before_each().await?;

    let _client = fake_stripe_api(vec![(
        "GET /v1/checkout/sessions",
        200,
        json!({
            "object": "list",
            "data": [],
            "has_more": false,
            "url": "/v1/checkout/sessions",
        }),
    )]);

    assert!(stripe.find_checkout_session("pi_test_elsewhere").await?.is_none());
    Ok(())
}
