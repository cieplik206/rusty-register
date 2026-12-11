//! Port of `packages/Webkul/PayGlocal/tests/Feature/PayGlocalPaymentTest.php`.

use app::models::checkout::Cart;
use app::models::sales::{Invoice, Order, OrderTransaction};
use app::payment::pay_glocal::PayGlocalPaymentStatus;
use app::support::php;
use app::support::routes::Param;
use laravel::http::client::{self, HttpFake};
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{signed_token, test_key_pair};
use crate::payment_helpers::{cart_session, create_cart_with_items, fresh_cart, guest_cart};
use crate::support::product::decimal;
use crate::support::{form_fields, merge, route, route_with, set_config};

/// The status URL PayGlocal's claims point at, and that `getTransactionStatus()` is asked about.
const STATUS_URL: &str = "https://api.uat.pygcl.com/gl/v1/payments/gl_o-test_gid/status?x-gl-token=token";

/// Where PayGlocal starts a hosted checkout.
const INITIATE_URL: &str = "*/gl/v1/payments/initiate/paycollect";

fn amount(value: &Option<Decimal>) -> f64 {
    value.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0)
}

fn merchant_txn_id(cart: &Cart) -> String {
    format!("PGL{}TTEST", cart.id)
}

/// `payGlocalCallbackClaims($cart)`: the claims PayGlocal signs into the `x-gl-token` it posts
/// back, in the shape it really sends.
fn pay_glocal_callback_claims(cart: &Cart) -> Value {
    json!({
        "gid": "gl_o-test_gid",
        "statusUrl": STATUS_URL,
        "Amount": cart.base_grand_total.as_ref().map(ToString::to_string),
        "merchantTxnId": merchant_txn_id(cart),
        "paymentMethod": "CARD",
        "status": PayGlocalPaymentStatus::SentForCapture.value(),
        "x-gl-merchantId": "test_merchant",
    })
}

/// `payGlocalStatusResponse($cart, $status, $dataOverrides)`: the body PayGlocal's status API
/// answers with, in the shape it really sends.
fn pay_glocal_status_response(cart: &Cart, status: &str, data_overrides: Value) -> Value {
    json!({
        "gid": "gl_o-test_gid",
        "status": status,
        "message": format!("Transaction is {}", status.to_lowercase()),
        "reasonCode": "GL-201-001",
        "data": merge(
            json!({
                "gid": "gl_o-test_gid",
                "payment-method": "CARD",
                "Amount": cart.base_grand_total.as_ref().map(ToString::to_string),
                "txnCurrency": cart.base_currency_code,
                "merchantTxnId": merchant_txn_id(cart),
                "status": status,
            }),
            data_overrides,
        ),
        "errors": null,
    })
}

/// `mockPayGlocalConfirmedStatus($cart, $dataOverrides)`: PayGlocal's status API, asked about the
/// claims' status URL, reporting the payment captured.
fn mock_pay_glocal_confirmed_status(http: HttpFake, cart: &Cart, data_overrides: Value) -> HttpFake {
    http.with(
        STATUS_URL.trim_start_matches("https://"),
        pay_glocal_status_response(cart, PayGlocalPaymentStatus::SentForCapture.value(), data_overrides),
    )
}

/// `mockPayGlocalCallbackToken($claims)`: the `x-gl-token` PayGlocal posts. Claims are signed
/// with the key the store verifies PayGlocal with; `None` stands for a token that does not
/// verify.
fn pay_glocal_callback_token(claims: Option<&Value>) -> String {
    match claims {
        Some(claims) => signed_token(claims),
        None => "forged".to_owned(),
    }
}

/// `driftPayGlocalCartTotals($cart, $amount)`: move the stored cart totals away from what its
/// items add up to, leaving the given instance as it was.
async fn drift_pay_glocal_cart_totals(cart: &Cart, by: f64) -> laravel::Result<()> {
    let mut drifted = cart.clone();

    update!(drifted {
        grand_total: decimal(amount(&cart.grand_total) + by),
        base_grand_total: decimal(amount(&cart.base_grand_total) + by),
        sub_total: decimal(amount(&cart.sub_total) + by),
        base_sub_total: decimal(amount(&cart.base_sub_total) + by),
    })
    .await?;

    Ok(())
}

/// `beforeEach`: no request leaves the test, and PayGlocal is configured. PHP's credentials are
/// `fake_public_key` and `fake_private_key` with `hasUsableKeys()` mocked to answer `true`; here
/// they are a real key pair, which the keys check accepts and which signs PayGlocal's tokens.
async fn before_each() -> laravel::Result<HttpFake> {
    let http = client::fake().prevent_stray_requests();

    let keys = test_key_pair();

    set_config(&[
        ("sales.payment_methods.payglocal.active", json!("1")),
        ("sales.payment_methods.payglocal.sandbox", json!("1")),
        ("sales.payment_methods.payglocal.merchant_id", json!("test_merchant")),
        (
            "sales.payment_methods.payglocal.public_key_id",
            json!("test_public_kid"),
        ),
        (
            "sales.payment_methods.payglocal.private_key_id",
            json!("test_private_kid"),
        ),
        (
            "sales.payment_methods.payglocal.payglocal_public_key",
            json!(keys.public),
        ),
        (
            "sales.payment_methods.payglocal.merchant_private_key",
            json!(keys.private),
        ),
        ("sales.payment_methods.payglocal.accepted_currencies", json!("USD,INR")),
    ])
    .await?;

    Ok(http)
}

async fn post_callback(app: &Application, token: &str) -> TestResponse {
    app.post(route("payglocal.callback"))
        .form(form_fields(json!({ "x-gl-token": token })))
        .await
}

async fn post_webhook(app: &Application, token: &str) -> TestResponse {
    app.post(route("payglocal.webhook"))
        .header("accept", "application/json")
        .json(json!({ "x-gl-token": token }))
        .await
}

async fn order_for(cart: &Cart) -> laravel::Result<Option<Order>> {
    Order::query().filter(Order::cart_id.eq(cart.id as i32)).first().await
}

// Redirect

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_configured_keys_cannot_be_used(app: Application) -> laravel::Result<()> {
    let _http = before_each().await?;

    // `hasUsableKeys()` mocked to answer `false`: keys that do not parse.
    set_config(&[
        (
            "sales.payment_methods.payglocal.payglocal_public_key",
            json!("fake_public_key"),
        ),
        (
            "sales.payment_methods.payglocal.merchant_private_key",
            json!("fake_private_key"),
        ),
    ])
    .await?;

    let response = app.get(route("payglocal.redirect")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_cart_currency_is_not_accepted(app: Application) -> laravel::Result<()> {
    let _http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    // `isCurrencySupported()` mocked to answer `false`: the merchant accepts none of the cart's
    // currencies.
    set_config(&[("sales.payment_methods.payglocal.accepted_currencies", json!("EUR"))]).await?;

    let response = app
        .get(route("payglocal.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_the_cart_when_the_cart_is_not_found(app: Application) -> laravel::Result<()> {
    let _http = before_each().await?;

    // `Cart::shouldReceive('getCart')->andReturn(null)`: a guest whose session holds no cart.
    let response = app.get(route("payglocal.redirect")).await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_send_the_customer_to_pay_glocal_without_recording_anything_of_its_own(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    // `initiatePayment()` mocked to return the gid and the redirect URL: PayGlocal starts the
    // hosted checkout there.
    let _http = http.with(
        INITIATE_URL,
        json!({
            "gid": "gl_o-test_gid",
            "data": {
                "redirectUrl": "https://api.uat.payglocal.in/gl/payflow-ui/?x-gl-token=token",
            },
        }),
    );

    let response = app
        .get(route("payglocal.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to("https://api.uat.payglocal.in/gl/payflow-ui/?x-gl-token=token");
    Ok(())
}

#[laravel::test]
async fn should_report_a_failure_when_pay_glocal_will_not_start_the_payment(app: Application) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    // `initiatePayment()` mocked to return `null`: PayGlocal rejects the request.
    let _http = http.with(
        INITIATE_URL,
        client::response().status(401).json(json!({
            "gid": "gl_a1c749eb78e03a33",
            "status": "REQUEST_ERROR",
            "message": "Authentication failed, please contact support",
        })),
    );

    let response = app
        .get(route("payglocal.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_who_has_to_sign_in_back_to_checkout_instead_of_starting_a_pay_glocal_payment(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!("0"))]).await?;

    let cart = create_cart_with_items("payglocal", guest_cart(), json!({})).await?;

    let http = http.with(
        INITIATE_URL,
        json!({
            "gid": "gl_o-test_gid",
            "data": { "redirectUrl": "https://api.uat.payglocal.in/gl/payflow-ui/?x-gl-token=token" },
        }),
    );

    let response = app
        .get(route("payglocal.redirect"))
        .with_session(cart_session(&cart))
        .await;

    response.assert_redirect_to(route("shop.checkout.onepage.index"));

    // `shouldNotReceive('initiatePayment')`.
    http.assert_not_sent(|request| request.url().contains("/gl/v1/payments/initiate/paycollect"));
    Ok(())
}

// Callback

#[laravel::test]
async fn should_settle_the_payment_and_create_the_order_with_an_invoice_from_the_callback(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({}));

    let response = post_callback(&app, &token).await;

    response.assert_redirect_to(route_with(
        "payglocal.success",
        vec![
            Param::Named("gid".into(), "gl_o-test_gid".into()),
            Param::Named("merchantTxnId".into(), merchant_txn_id(&cart)),
        ],
    ));

    let order = order_for(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(order.status.as_deref(), Some("processing"));

    let order_transaction = OrderTransaction::query()
        .filter(OrderTransaction::transaction_id.eq("gl_o-test_gid"))
        .first()
        .await?
        .expect("the payment was recorded");

    assert_eq!(order_transaction.order_id, order.id);
    assert_eq!(
        order_transaction.status.as_deref(),
        Some(PayGlocalPaymentStatus::SentForCapture.value())
    );
    assert_eq!(amount(&order_transaction.amount), amount(&order.base_grand_total));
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

#[laravel::test]
async fn should_not_start_a_session_when_receiving_the_callback(app: Application) -> laravel::Result<()> {
    let _http = before_each().await?;

    let response = app.post(route("payglocal.callback")).await;

    assert!(response.headers().get_all("set-cookie").iter().next().is_none());
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_the_callback_token_is_not_signed_by_pay_glocal(
    app: Application,
) -> laravel::Result<()> {
    let _http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(None);

    post_callback(&app, &token).await;

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_pay_glocal_does_not_confirm_the_payment(app: Application) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = http.with(
        "*/status*",
        pay_glocal_status_response(&cart, PayGlocalPaymentStatus::IssuerDecline.value(), json!({})),
    );

    post_callback(&app, &token).await;

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_the_gateway_cannot_be_reached_to_confirm_the_payment(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    // `getTransactionStatus()` mocked to return `null`: the status API cannot be reached.
    let _http = http.with("*/status*", client::failed_connection());

    post_callback(&app, &token).await;

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_place_no_order_when_the_token_carries_no_status_url_to_confirm_against(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let mut claims = pay_glocal_callback_claims(&cart);

    claims
        .as_object_mut()
        .expect("the claims are an object")
        .remove("statusUrl");

    let token = pay_glocal_callback_token(Some(&claims));

    let http = mock_pay_glocal_confirmed_status(http, &cart, json!({}));

    post_callback(&app, &token).await;

    // `shouldNotReceive('getTransactionStatus')`.
    http.assert_not_sent(|request| request.url().contains("/status"));

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_believe_pay_glocal_over_the_token_when_the_two_disagree(app: Application) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = http.with(
        "*/status*",
        pay_glocal_status_response(&cart, PayGlocalPaymentStatus::CustomerCancelled.value(), json!({})),
    );

    post_callback(&app, &token).await;

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

// Success Page

#[laravel::test]
async fn should_show_the_customer_the_order_the_callback_placed(app: Application) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({}));

    post_callback(&app, &token).await;

    let response = app
        .get(route_with(
            "payglocal.success",
            vec![Param::Named("merchantTxnId".into(), merchant_txn_id(&cart))],
        ))
        .await;

    response.assert_redirect_to(route("shop.checkout.onepage.success"));

    let order = order_for(&cart).await?.expect("an order was placed for the cart");

    response.assert_session_has("order_id", order.id);
    Ok(())
}

#[laravel::test]
async fn should_not_be_made_to_place_an_order_by_typing_a_reference(app: Application) -> laravel::Result<()> {
    let _http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let response = app
        .get(route_with(
            "payglocal.success",
            vec![
                Param::Named("gid".into(), "gl_o-test_gid".into()),
                Param::Named("merchantTxnId".into(), merchant_txn_id(&cart)),
            ],
        ))
        .await;

    response.assert_redirect_to(route("shop.checkout.cart.index"));

    response.assert_session_present("error");

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

// Webhook

#[laravel::test]
async fn should_create_the_order_from_a_webhook_when_the_customer_never_came_back(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({}));

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    response.assert_json_path("status", "order_created");

    assert!(order_for(&cart).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn should_not_create_a_second_order_when_the_webhook_arrives_after_the_callback(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({}));

    post_callback(&app, &token).await;

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    response.assert_json_path("status", "order_already_exists");

    assert_eq!(
        Order::query().filter(Order::cart_id.eq(cart.id as i32)).count().await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_ask_pay_glocal_to_retry_the_webhook_when_the_gateway_cannot_be_reached(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    // `getTransactionStatus()` mocked to return `null`: the status API cannot be reached.
    let _http = http.with("*/status*", client::failed_connection());

    let response = post_webhook(&app, &token).await;

    response.assert_status(500);

    response.assert_json_path("status", "error");

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_ignore_a_webhook_whose_token_is_not_signed_by_pay_glocal(app: Application) -> laravel::Result<()> {
    let _http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(None);

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    response.assert_json_path("status", "transaction_not_found");

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

// Captured Payment Verification

#[laravel::test]
async fn should_refuse_to_place_the_order_when_the_cart_no_longer_totals_what_was_captured(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(
        http,
        &cart,
        json!({ "Amount": php::float_to_string(amount(&cart.base_grand_total) + 100.0) }),
    );

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    response.assert_json_path("status", "payment_not_confirmed");

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_place_the_order_when_pay_glocal_reports_no_amount_at_all(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({ "Amount": null }));

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    response.assert_json_path("status", "payment_not_confirmed");

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_settle_against_the_totals_collect_totals_recalculated_not_the_stale_ones_it_was_handed(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    drift_pay_glocal_cart_totals(&cart, 500.0).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({}));

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    let order = order_for(&cart).await?.expect("an order was placed for the cart");

    assert_eq!(amount(&order.base_grand_total), amount(&cart.base_grand_total));
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_place_the_order_when_the_cart_currency_no_longer_matches_what_was_captured(
    app: Application,
) -> laravel::Result<()> {
    let http = before_each().await?;

    let cart = create_cart_with_items("payglocal", json!({}), json!({})).await?;

    let token = pay_glocal_callback_token(Some(&pay_glocal_callback_claims(&cart)));

    let _http = mock_pay_glocal_confirmed_status(http, &cart, json!({ "txnCurrency": "EUR" }));

    let response = post_webhook(&app, &token).await;

    response.assert_ok();

    response.assert_json_path("status", "payment_not_confirmed");

    assert!(order_for(&cart).await?.is_none());
    Ok(())
}
