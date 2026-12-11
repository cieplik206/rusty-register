//! `Webkul\PhonePe\Http\Controllers\PhonePeController`: PhonePe's checkout, the shopper's
//! return and the server-to-server webhook.

use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    flash_and_redirect, invoice, order_of_cart, payment_method, redirect_to_sign_in, requires_sign_in_to_checkout,
};
use crate::http::cart::cart;
use crate::http::handlers::shop::{input, json};
use crate::models::checkout::Cart as CartModel;
use crate::models::sales::{Order, OrderTransaction};
use crate::payment::phone_pe::{PhonePe, amount_in_paise};
use crate::product::data::{is_empty, to_number};
use crate::sales::order_creation;
use crate::sales::transformers::order_resource_with_payment_data;
use crate::support::core::{self, config::display};
use crate::support::routes::{self, Param};
use crate::support::translator::trans;

/// `PhonePeController::PAYMENT_SUCCESS`.
const PAYMENT_SUCCESS: &str = "success";

/// `phonepe.redirect`: the payment started and the shopper sent to PhonePe.
pub async fn redirect(session: Session) -> laravel::Result<Response> {
    let phone_pe = PhonePe;

    if !phone_pe.has_valid_credentials().await? {
        return to_cart(&session, trans("phonepe::app.response.provide-credentials", &[]));
    }

    let Some(model) = cart().await.get_cart().await? else {
        return to_cart(&session, trans("phonepe::app.response.cart-not-found", &[]));
    };

    if requires_sign_in_to_checkout(&session).await? {
        return redirect_to_sign_in();
    }

    let currency = model
        .base_currency_code
        .clone()
        .unwrap_or_else(|| core::current().base_currency_code())
        .to_uppercase();

    if !phone_pe.is_currency_supported(&currency) {
        return to_cart(
            &session,
            trans(
                "phonepe::app.response.supported-currency-error",
                &[
                    ("currency", &currency),
                    ("supportedCurrencies", &phone_pe.supported_currencies().join(", ")),
                ],
            ),
        );
    }

    let Some(payment_url) = phone_pe.initiate_payment(&model).await? else {
        return to_cart(&session, trans("phonepe::app.response.phonepe-payment-failed", &[]));
    };

    Ok(Redirect::to(payment_url).into_response())
}

/// `phonepe.callback`: the shopper back from PhonePe, the order placed once PhonePe confirms the
/// payment.
pub async fn callback(session: Session) -> laravel::Result<Response> {
    let merchant_order_id = match &input()["merchantOrderId"] {
        value if is_empty(value) => None,
        value => Some(display(value)),
    };

    let Some(merchant_order_id) = merchant_order_id else {
        return to_cart(
            &session,
            trans("phonepe::app.response.phonepe-payment-reference-missing", &[]),
        );
    };

    match settle_return(&session, &merchant_order_id).await {
        Ok(response) => Ok(response),
        Err(error) => {
            laravel::report(error);
            to_cart(&session, trans("phonepe::app.response.order-creation-failed", &[]))
        }
    }
}

/// The `try` of `callback`.
async fn settle_return(session: &Session, merchant_order_id: &str) -> laravel::Result<Response> {
    let response = PhonePe.check_payment_status(merchant_order_id).await?;

    let state = display_or_empty(&response["data"]["state"]).to_uppercase();

    if state == "PENDING" {
        session.flash("info", trans("phonepe::app.response.phonepe-payment-pending", &[]));
        session.put("phonepe.pending_order_id", merchant_order_id);

        return to_cancel(merchant_order_id);
    }

    if state == "FAILED" {
        session.flash("warning", trans("phonepe::app.response.phonepe-payment-failed", &[]));

        return to_cancel(merchant_order_id);
    }

    let Some(cart_id) = udf1(&response) else {
        session.flash("info", trans("phonepe::app.response.cart-not-found", &[]));

        return to_cancel(merchant_order_id);
    };

    let Some(model) = CartModel::find(cart_id).await? else {
        session.flash("info", trans("phonepe::app.response.cart-not-found", &[]));

        return to_cancel(merchant_order_id);
    };

    let existing_order = order_of_cart(cart_id).await?;

    if existing_order.is_none() {
        let facade = cart().await;
        facade.set_cart(model).await?;
        facade.collect_totals().await?;

        let Some(model) = facade.get_cart().await? else {
            session.flash("info", trans("phonepe::app.response.cart-not-found", &[]));

            return to_cancel(merchant_order_id);
        };

        if facade.has_error().await? || !paid_amount_covers_cart(&response, &model) {
            session.flash("warning", trans("phonepe::app.response.phonepe-payment-failed", &[]));

            return to_cancel(merchant_order_id);
        }

        let additional = json!({
            "phonePe_merchant_order_id": merchant_order_id,
            "phonePe_token": or_empty(&response["data"]["token"]),
            "phonePe_status": state,
        });

        place_order(&model, &response, additional).await?;

        facade.deactivate_cart().await?;
    }

    // PHP flashes the order it found before placing one, so a fresh order flashes no id.
    session.flash("order_id", existing_order.map(|order| order.id));

    flash_and_redirect(
        session,
        "success",
        trans("phonepe::app.response.payment-success", &[]),
        "shop.checkout.onepage.success",
    )
}

/// `phonepe.cancel`.
pub async fn cancel() -> laravel::Result<Response> {
    Ok(routes::redirect("shop.checkout.cart.index")?.into_response())
}

/// `phonepe.webhook`: PhonePe's notification of a completed order, settled against the status
/// PhonePe confirms.
pub async fn webhook() -> laravel::Result<Response> {
    match settle_webhook(&input()).await {
        Ok(body) => Ok(json(StatusCode::OK, body)),
        Err(error) => {
            laravel::report(error);
            Ok(json(StatusCode::INTERNAL_SERVER_ERROR, json!({ "status": "error" })))
        }
    }
}

/// The `try` of `webhook`.
async fn settle_webhook(payload: &Value) -> laravel::Result<Value> {
    let merchant_order_id = match &payload["payload"]["merchantOrderId"] {
        value if is_empty(value) => None,
        value => Some(display(value)),
    };

    let state = display_or_empty(&payload["payload"]["state"]).to_uppercase();

    let Some(merchant_order_id) =
        merchant_order_id.filter(|_| ["CHECKOUT_ORDER_COMPLETED", "COMPLETED", "SUCCESS"].contains(&state.as_str()))
    else {
        return Ok(json!({ "status": "skipped" }));
    };

    let response = PhonePe.check_payment_status(&merchant_order_id).await?;

    let verified_state = display_or_empty(&response["data"]["state"]).to_uppercase();

    if !["COMPLETED", "SUCCESS"].contains(&verified_state.as_str()) {
        return Ok(json!({ "status": "payment_not_confirmed" }));
    }

    let Some(cart_id) = udf1(&response) else {
        return Ok(json!({ "status": "cart_not_found" }));
    };

    let model = CartModel::find(cart_id)
        .await?
        .filter(|cart| cart.is_active == Some(true) || cart.is_buy_now == Some(true));

    let Some(model) = model else {
        return Ok(json!({ "status": "cart_inactive" }));
    };

    if let Some(order) = order_of_cart(cart_id).await? {
        return Ok(json!({ "status": "order_already_exists", "order_id": order.id }));
    }

    let facade = cart().await;
    facade.set_cart(model).await?;
    facade.collect_totals().await?;

    let Some(model) = facade.get_cart().await? else {
        return Ok(json!({ "status": "cart_inactive" }));
    };

    if !paid_amount_covers_cart(&response, &model) {
        return Ok(json!({ "status": "amount_mismatch" }));
    }

    let additional = json!({
        "phonePe_merchant_order_id": merchant_order_id,
        "phonePe_token": or_empty(&response["data"]["token"]),
        "phonePe_status": verified_state,
        "phonePe_source": "webhook",
    });

    let order = place_order(&model, &response, additional).await?;

    facade.deactivate_cart().await?;

    Ok(json!({ "status": "order_created", "order_id": order.id }))
}

/// The order of the cart, set processing and invoiced with PhonePe's transaction.
async fn place_order(cart: &CartModel, response: &Value, additional: Value) -> laravel::Result<Order> {
    let mut data = order_resource_with_payment_data(cart, input()["orderData"].clone()).await?;
    data["payment"]["additional"] = additional;

    let mut order = order_creation::create(&data).await?;

    update!(order {
        status: Some("processing".to_owned())
    })
    .await?;

    if order.can_invoice().await? {
        let invoice = invoice(&order).await?;
        let method = payment_method(&order).await?;

        create!(OrderTransaction {
            transaction_id: display_or_empty(&response["data"]["paymentDetails"][0]["transactionId"]),
            status: Some(PAYMENT_SUCCESS.to_owned()),
            r#type: method.clone(),
            payment_method: method,
            order_id: order.id,
            invoice_id: invoice.id,
            amount: order.base_grand_total.clone(),
            data: Some(response["raw"].clone()),
        })
        .await?;
    }

    Ok(order)
}

/// `paidAmountCoversCart($response, $cart)`: PhonePe took the cart's amount, in paise, in its
/// currency.
fn paid_amount_covers_cart(response: &Value, cart: &CartModel) -> bool {
    let paid = &response["data"]["amount"];

    if paid.is_null() {
        return false;
    }

    let currency = match &response["data"]["currency"] {
        Value::Null => cart.base_currency_code.clone().unwrap_or_default(),
        currency => display(currency),
    };

    to_number(paid).map_or(0, |paid| paid.trunc() as i64) == amount_in_paise(cart)
        && currency.to_uppercase() == cart.base_currency_code.clone().unwrap_or_default().to_uppercase()
}

/// `$response['data']['metaInfo']['udf1'] ?? null`, when it names a cart.
fn udf1(response: &Value) -> Option<u32> {
    let udf1 = &response["data"]["metaInfo"]["udf1"];

    if is_empty(udf1) {
        return None;
    }

    to_number(udf1).map(|id| id.trunc() as u32)
}

/// `$value ?? ''` as text.
fn display_or_empty(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        value => display(value),
    }
}

/// `$value ?? ''`.
fn or_empty(value: &Value) -> Value {
    match value {
        Value::Null => json!(""),
        value => value.clone(),
    }
}

/// `redirect()->route('phonepe.cancel', ['merchantOrderId' => $merchantOrderId])`.
fn to_cancel(merchant_order_id: &str) -> laravel::Result<Response> {
    Ok(Redirect::to(routes::url(
        "phonepe.cancel",
        vec![Param::Named("merchantOrderId".into(), merchant_order_id.to_owned())],
    )?)
    .into_response())
}

fn to_cart(session: &Session, message: String) -> laravel::Result<Response> {
    flash_and_redirect(session, "error", message, "shop.checkout.cart.index")
}
