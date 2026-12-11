//! `Webkul\PayU\Http\Controllers\PayUController`: PayU's hosted checkout form, its return legs
//! and its server-to-server notification.

use laravel::cache;
use laravel::model::create;
use laravel::numeric::Decimal;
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
use crate::payment::pay_u::PayU;
use crate::product::data::to_number;
use crate::support::core::{self, config::display};
use crate::support::php;
use crate::support::translator::trans;

/// `PayUController::PAYMENT_SUCCESS`.
const PAYMENT_SUCCESS: &str = "success";

/// `payu.redirect`: the page that posts the cart's payment form to PayU.
pub async fn redirect(session: Session) -> laravel::Result<Response> {
    let pay_u = PayU;

    if !pay_u.has_valid_credentials().await? {
        return to_cart(&session, trans("payu::app.response.provide-credentials", &[]));
    }

    let Some(model) = cart().await.get_cart().await? else {
        return to_cart(&session, trans("payu::app.response.cart-not-found", &[]));
    };

    if requires_sign_in_to_checkout(&session).await? {
        return redirect_to_sign_in();
    }

    let currency = model
        .base_currency_code
        .clone()
        .unwrap_or_else(|| core::current().base_currency_code())
        .to_uppercase();

    if !pay_u.is_currency_supported(&currency) {
        return to_cart(
            &session,
            trans(
                "payu::app.response.supported-currency-error",
                &[
                    ("currency", &currency),
                    ("supportedCurrencies", &pay_u.supported_currencies().join(", ")),
                ],
            ),
        );
    }

    let payment_data = pay_u.payment_data(&model).await?;

    Ok(view(
        "payu.checkout.redirect",
        json!({
            "paymentUrl": pay_u.payment_url().await?,
            "paymentData": payment_data,
        }),
    )
    .into_response())
}

/// `payu.success`.
pub async fn success(session: Session) -> laravel::Result<Response> {
    let response = input();

    if !PayU.verify_hash(&response).await? {
        return to_cart(&session, trans("payu::app.response.hash-mismatch", &[]));
    }

    let Some(cart_id) = udf1(&response) else {
        return to_cart(&session, trans("payu::app.response.invalid-transaction", &[]));
    };

    match place_order(cart_id, &response).await {
        Ok(Some(order)) => {
            session.flash("order_id", order.id);
            flash_and_redirect(
                &session,
                "success",
                trans("payu::app.response.payment-success", &[]),
                "shop.checkout.onepage.success",
            )
        }
        Ok(None) => to_cart(&session, order_failure_message(cart_id).await?),
        Err(error) => {
            laravel::report(error);
            to_cart(&session, trans("payu::app.response.order-creation-failed", &[]))
        }
    }
}

/// `payu.failure`.
pub async fn failure(session: Session) -> laravel::Result<Response> {
    to_cart(&session, trans("payu::app.response.payment-failed", &[]))
}

/// `payu.cancel`.
pub async fn cancel(session: Session) -> laravel::Result<Response> {
    flash_and_redirect(
        &session,
        "warning",
        trans("payu::app.response.payment-cancelled", &[]),
        "shop.checkout.cart.index",
    )
}

/// `payu.webhook`: the order of a payment whose customer never came back to the store, answering
/// with an error only when PayU should send the notification again.
pub async fn webhook() -> laravel::Result<Response> {
    let response = input();

    if !PayU.verify_hash(&response).await? {
        return Ok(json(StatusCode::BAD_REQUEST, json!({ "status": "invalid_hash" })));
    }

    let Some(cart_id) = udf1(&response) else {
        return Ok(json(
            StatusCode::BAD_REQUEST,
            json!({ "status": "invalid_transaction" }),
        ));
    };

    match place_order(cart_id, &response).await {
        Ok(order) => Ok(json(
            StatusCode::OK,
            json!({ "status": if order.is_some() { "order_placed" } else { "order_not_placed" } }),
        )),
        Err(error) => {
            laravel::report(error);
            Ok(json(StatusCode::INTERNAL_SERVER_ERROR, json!({ "status": "error" })))
        }
    }
}

/// `(int) $response['udf1']`, when the response names a cart (`! ($response['udf1'] ?? null)`
/// refuses an empty or zero one).
fn udf1(response: &Value) -> Option<u32> {
    let udf1 = &response["udf1"];

    if php_falsy(udf1) {
        return None;
    }

    Some(to_number(udf1).map_or(0, |id| id.trunc() as u32))
}

/// PHP's falsiness of a request value: missing, empty, `"0"`.
fn php_falsy(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty() || text == "0",
        Value::Bool(flag) => !flag,
        Value::Number(number) => number.as_f64() == Some(0.0),
        _ => false,
    }
}

/// `orderFailureMessage($cartId)`: a cart still active no longer matches what was paid; one that
/// is gone or done names the cart.
async fn order_failure_message(cart_id: u32) -> laravel::Result<String> {
    let active = CartModel::find(cart_id)
        .await?
        .is_some_and(|cart| cart.is_active == Some(true));

    Ok(trans(
        if active {
            "payu::app.response.invalid-transaction"
        } else {
            "payu::app.response.cart-not-found"
        },
        &[],
    ))
}

/// `placeOrder($response)`: the cart's order, placed once under a lock however many times the
/// customer and PayU report the payment.
async fn place_order(cart_id: u32, response: &Value) -> laravel::Result<Option<Order>> {
    cache::lock(&format!("payu.order.{cart_id}"), 30.seconds())?
        .block(10.seconds())
        .get(async || place_order_locked(cart_id, response).await)
        .await
}

async fn place_order_locked(cart_id: u32, response: &Value) -> laravel::Result<Option<Order>> {
    if let Some(order) = order_of_cart(cart_id).await? {
        return Ok(Some(order));
    }

    let Some((facade, model)) = collect_cart(cart_id).await? else {
        return Ok(None);
    };

    if facade.has_error().await? || !payment_covers_cart(response, &model).await? {
        return Ok(None);
    }

    let field = |key: &str| match response.get(key) {
        None | Some(Value::Null) => json!(""),
        Some(value) => value.clone(),
    };

    let order = create_processing_order(
        &model,
        json!({
            "payu_txnid": field("txnid"),
            "payu_mihpayid": field("mihpayid"),
            "payu_mode": field("mode"),
            "payu_status": field("status"),
        }),
    )
    .await?;

    if order.can_invoice().await? {
        let invoice = invoice(&order).await?;
        let method = payment_method(&order).await?;

        let amount = match response.get("amount") {
            None | Some(Value::Null) => order.base_grand_total.clone(),
            Some(amount) => display(amount).trim().parse::<Decimal>().ok(),
        };

        create!(OrderTransaction {
            transaction_id: display(&field("txnid")),
            status: Some(PAYMENT_SUCCESS.to_owned()),
            r#type: method.clone(),
            payment_method: method,
            order_id: order.id,
            invoice_id: invoice.id,
            amount: amount,
            data: Some(response.clone()),
        })
        .await?;
    }

    facade.deactivate_cart().await?;

    Ok(Some(order))
}

/// `paymentCoversCart($response, $cart)`: PayU reports the response paid, for the cart's amount,
/// under a transaction no order was paid with before.
async fn payment_covers_cart(response: &Value, cart: &CartModel) -> laravel::Result<bool> {
    if response["status"].as_str() != Some(PAYMENT_SUCCESS) {
        return Ok(false);
    }

    let transaction_id = match response.get("txnid") {
        None | Some(Value::Null) => String::new(),
        Some(value) => display(value),
    };

    if php_falsy(&Value::String(transaction_id.clone()))
        || OrderTransaction::query()
            .filter(OrderTransaction::transaction_id.eq(transaction_id.as_str()))
            .exists()
            .await?
    {
        return Ok(false);
    }

    let amount = to_number(&response["amount"]).unwrap_or(0.0);

    Ok(php::round(amount, 2) == php::round(float_or_zero(cart.base_grand_total.as_ref()), 2))
}

fn to_cart(session: &Session, message: String) -> laravel::Result<Response> {
    flash_and_redirect(session, "error", message, "shop.checkout.cart.index")
}
