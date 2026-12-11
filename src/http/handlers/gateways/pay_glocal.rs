//! `Webkul\PayGlocal\Http\Controllers\PayGlocalController`: PayGlocal's hosted checkout, the
//! signed callback that settles the payment, the page that shows its outcome and the webhook.

use laravel::cache;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    collect_cart, create_processing_order, flash_and_redirect, invoice, order_of_cart, payment_method,
    redirect_to_sign_in, requires_sign_in_to_checkout,
};
use crate::checkout::float_or_zero;
use crate::http::cart::cart;
use crate::http::handlers::shop::{input, json};
use crate::models::checkout::Cart as CartModel;
use crate::models::sales::{Order, OrderTransaction};
use crate::payment::pay_glocal::{self, PayGlocal, PayGlocalPaymentStatus};
use crate::support::core::{self, config::display};
use crate::support::php;
use crate::support::routes::{self, Param};
use crate::support::translator::trans;

/// `payglocal.redirect`: the payment initiated and the customer sent to PayGlocal's hosted
/// checkout.
pub async fn redirect(session: Session) -> laravel::Result<Response> {
    let pay_glocal = PayGlocal;

    if !pay_glocal.has_valid_credentials().await? || !pay_glocal.has_usable_keys().await? {
        return to_cart(&session, trans("payglocal::app.response.provide-credentials", &[]));
    }

    let Some(model) = cart().await.get_cart().await? else {
        return to_cart(&session, trans("payglocal::app.response.cart-not-found", &[]));
    };

    if requires_sign_in_to_checkout(&session).await? {
        return redirect_to_sign_in();
    }

    let currency = pay_glocal.currency(&model).await?;

    if !pay_glocal.is_currency_supported(&currency).await? {
        let supported = pay_glocal.accepted_currencies().await?.join(", ");
        return to_cart(
            &session,
            trans(
                "payglocal::app.response.supported-currency-error",
                &[("currency", &currency), ("supportedCurrencies", &supported)],
            ),
        );
    }

    let response = pay_glocal
        .initiate_payment(&model, &pay_glocal.generate_merchant_txn_id(model.id))
        .await?;

    let Some(response) = response else {
        return to_cart(&session, trans("payglocal::app.response.payment-failed", &[]));
    };

    Ok(Redirect::to(display(&response["redirectUrl"])).into_response())
}

/// `payglocal.callback`: the payment settled as the customer comes back from the hosted
/// checkout, the last point PayGlocal's signature still covers. It runs without a session.
pub async fn callback(request: Request) -> laravel::Result<Response> {
    let claims = verified_claims(&request).await?;

    if let Err(error) = settle(&claims).await {
        laravel::report(error);
    }

    let mut params = Vec::new();
    for key in ["gid", "merchantTxnId"] {
        let value = &claims[key];
        if !php_falsy(value) {
            params.push(Param::Named(key.into(), display(value)));
        }
    }

    Ok(Redirect::to(routes::url("payglocal.success", params)?).into_response())
}

/// `payglocal.success`: what became of the payment the callback settled, looked up by the
/// reference in the query string and never created here.
pub async fn success(session: Session) -> laravel::Result<Response> {
    let merchant_txn_id = core::current().request().query.get("merchantTxnId").map(display);

    let cart_id = match PayGlocal.parse_cart_id(merchant_txn_id.as_deref()) {
        Some(cart_id) => Some(cart_id),
        None => cart().await.get_cart().await?.map(|cart| cart.id),
    };

    let order = match cart_id.filter(|id| *id != 0) {
        Some(cart_id) => order_of_cart(cart_id).await?,
        None => None,
    };

    let Some(order) = order else {
        return to_cart(&session, trans("payglocal::app.response.payment-failed", &[]));
    };

    session.flash("order_id", order.id);

    flash_and_redirect(
        &session,
        "success",
        trans("payglocal::app.response.payment-success", &[]),
        "shop.checkout.onepage.success",
    )
}

/// `payglocal.webhook`: PayGlocal's server-to-server notification.
pub async fn webhook(request: Request) -> laravel::Result<Response> {
    match settle_webhook(&request).await {
        Ok(body) => Ok(json(StatusCode::OK, body)),
        Err(error) => {
            laravel::report(error);
            Ok(json(StatusCode::INTERNAL_SERVER_ERROR, json!({ "status": "error" })))
        }
    }
}

/// The `try` of `webhook`.
async fn settle_webhook(request: &Request) -> laravel::Result<Value> {
    let claims = verified_claims(request).await?;

    if is_empty_claims(&claims) {
        return Ok(json!({ "status": "transaction_not_found" }));
    }

    let cart_id = PayGlocal.parse_cart_id(text(&claims["merchantTxnId"]).as_deref());

    if let Some(cart_id) = cart_id.filter(|id| *id != 0)
        && let Some(order) = order_of_cart(cart_id).await?
    {
        return Ok(json!({ "status": "order_already_exists", "order_id": order.id }));
    }

    Ok(match settle(&claims).await? {
        Some(order) => json!({ "status": "order_created", "order_id": order.id }),
        None => json!({ "status": "payment_not_confirmed" }),
    })
}

/// `verifiedClaims()`: the claims of the token PayGlocal signed, from the `x-gl-token` input or
/// the raw body, or none when PayGlocal did not sign it.
async fn verified_claims(request: &Request) -> laravel::Result<Value> {
    let token = match input().get("x-gl-token") {
        Some(token) if !php_falsy(token) => display(token),
        _ => request
            .content()
            .map(|body| String::from_utf8_lossy(body).trim().to_owned())
            .unwrap_or_default(),
    };

    if php_falsy(&Value::String(token.clone())) {
        return Ok(json!([]));
    }

    Ok(pay_glocal::verify(&token).await?.unwrap_or_else(|| json!([])))
}

/// `settle($claims)`: the payment confirmed with PayGlocal and turned into an order, its outcome
/// read back from the gateway so a replayed or stale token settles nothing the gateway would not.
async fn settle(claims: &Value) -> laravel::Result<Option<Order>> {
    let pay_glocal = PayGlocal;

    let Some(cart_id) = pay_glocal
        .parse_cart_id(text(&claims["merchantTxnId"]).as_deref())
        .filter(|id| *id != 0)
    else {
        return Ok(None);
    };

    let Some(status_url) = text(&claims["statusUrl"]).filter(|url| !php_falsy(&Value::String(url.clone()))) else {
        return Ok(None);
    };

    let Some(response) = pay_glocal.transaction_status(Some(&status_url)).await? else {
        return Err(laravel::Error::msg(format!(
            "PayGlocal did not answer the status call for cart {cart_id}."
        )));
    };

    let status = PayGlocalPaymentStatus::try_from_value(&text(&response["status"]).unwrap_or_default().to_uppercase());

    if !status.is_some_and(PayGlocalPaymentStatus::is_successful) {
        return Ok(None);
    }

    place_order(cart_id, text(&claims["gid"]), &response).await
}

/// `placeOrder($cartId, $gid, $response)`: the captured payment turned into an order once, under
/// a lock.
async fn place_order(cart_id: u32, gid: Option<String>, response: &Value) -> laravel::Result<Option<Order>> {
    cache::lock(&format!("payglocal.order.{cart_id}"), 30.seconds())?
        .block(10.seconds())
        .get(async || place_order_locked(cart_id, gid.as_deref(), response).await)
        .await
}

async fn place_order_locked(cart_id: u32, gid: Option<&str>, response: &Value) -> laravel::Result<Option<Order>> {
    if let Some(order) = order_of_cart(cart_id).await? {
        return Ok(Some(order));
    }

    let Some((facade, model)) = collect_cart(cart_id).await? else {
        return Ok(None);
    };

    if !amount_matches(&model, response).await? {
        return Ok(None);
    }

    let pay_glocal = PayGlocal;
    let captured = PayGlocalPaymentStatus::SentForCapture.value();

    let order = create_processing_order(
        &model,
        json!({
            "payglocal_gid": gid,
            "payglocal_merchant_txn_id": pay_glocal.reported_merchant_txn_id(response),
            "payglocal_status": captured,
        }),
    )
    .await?;

    if order.can_invoice().await? {
        let invoice = invoice(&order).await?;
        let method = payment_method(&order).await?;

        create!(OrderTransaction {
            transaction_id: gid.unwrap_or_default().to_owned(),
            status: Some(captured.to_owned()),
            r#type: method.clone(),
            payment_method: method,
            order_id: order.id,
            invoice_id: invoice.id,
            amount: order.base_grand_total.clone(),
            data: Some(response.clone()),
        })
        .await?;
    }

    facade.deactivate_cart().await?;

    Ok(Some(order))
}

/// `amountMatches($cart, $response)`: the cart still totals what PayGlocal reports having taken,
/// in the currency it was charged in; no amount reported refuses it.
async fn amount_matches(cart: &CartModel, response: &Value) -> laravel::Result<bool> {
    let pay_glocal = PayGlocal;
    let currency = pay_glocal.currency(cart).await?;

    if let Some(captured) = pay_glocal.captured_currency(response)
        && !captured.is_empty()
        && currency != captured
    {
        return Ok(false);
    }

    let Some(amount) = pay_glocal.captured_amount(response) else {
        return Ok(false);
    };

    let decimal = pay_glocal.currency_decimal(Some(&currency)).await? as i32;

    Ok(php::round(amount, decimal) == php::round(float_or_zero(cart.base_grand_total.as_ref()), decimal))
}

/// `$claims` is `[]`.
fn is_empty_claims(claims: &Value) -> bool {
    match claims {
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => true,
    }
}

/// A claim as PHP's `?string` reads it.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        value => Some(display(value)),
    }
}

/// PHP's falsiness of a request or claim value.
fn php_falsy(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty() || text == "0",
        Value::Bool(flag) => !flag,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
    }
}

fn to_cart(session: &Session, message: String) -> laravel::Result<Response> {
    flash_and_redirect(session, "error", message, "shop.checkout.cart.index")
}
