//! `Webkul\Stripe\Http\Controllers\StripeController`: Stripe Checkout's redirect, return legs and
//! webhook.

use laravel::cache;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    add_comment, collect_cart, create_processing_order, flash_and_redirect, invoice, order_of_cart, payment_method,
    redirect_to_sign_in, requires_sign_in_to_checkout,
};
use crate::checkout::{float, float_or_zero};
use crate::http::cart::cart;
use crate::http::handlers::shop::{input, json};
use crate::models::checkout::Cart as CartModel;
use crate::models::sales::{Order, OrderItem, OrderTransaction};
use crate::payment::stripe::{CheckoutSession, Stripe};
use crate::sales::refunds::{self, NewRefund, NewRefundItems};
use crate::support::core::{self, config::display};
use crate::support::php;
use crate::support::routes;
use crate::support::translator::trans;

/// `stripe.standard.redirect`.
pub async fn redirect(session: Session) -> laravel::Result<Response> {
    let stripe = Stripe;

    if !stripe.has_valid_credentials().await? {
        return to_cart(&session, trans("stripe::app.response.provide-credentials", &[]));
    }

    let Some(model) = cart().await.get_cart().await? else {
        return to_cart(&session, trans("stripe::app.response.cart-not-found", &[]));
    };

    if requires_sign_in_to_checkout(&session).await? {
        return redirect_to_sign_in();
    }

    match stripe.create_checkout_session(&model).await {
        Ok(checkout_session) => Ok(Redirect::to(checkout_session.url.unwrap_or_default()).into_response()),
        Err(error) => to_cart(
            &session,
            format!("{}: {error}", trans("stripe::app.response.payment-failed", &[])),
        ),
    }
}

/// `stripe.payment.success`.
pub async fn success(session: Session) -> laravel::Result<Response> {
    let session_id = display(&input()["session_id"]);

    if session_id.is_empty() {
        return to_cart(&session, trans("stripe::app.response.invalid-session", &[]));
    }

    match settle_return(&session, &session_id).await {
        Ok(response) => Ok(response),
        Err(error) => to_cart(
            &session,
            format!("{}: {error}", trans("stripe::app.response.verification-failed", &[])),
        ),
    }
}

/// The `try` of `success`.
async fn settle_return(session: &Session, session_id: &str) -> laravel::Result<Response> {
    let Some(checkout_session) = Stripe.retrieve_checkout_session(session_id).await? else {
        return to_cart(session, trans("stripe::app.response.session-invalid", &[]));
    };

    let Some(cart_id) = metadata_cart_id(&checkout_session) else {
        return to_cart(session, trans("stripe::app.response.cart-not-found", &[]));
    };

    let Some(order) = place_order(&checkout_session).await? else {
        let still_active = CartModel::find(cart_id)
            .await?
            .is_some_and(|cart| cart.is_active == Some(true));

        return to_cart(
            session,
            trans(
                if still_active {
                    "stripe::app.response.cart-changed"
                } else {
                    "stripe::app.response.cart-processed"
                },
                &[],
            ),
        );
    };

    session.flash("order_id", order.id);
    session.flash("success", trans("stripe::app.response.payment-success", &[]));

    Ok(routes::redirect("shop.checkout.onepage.success")?.into_response())
}

/// `stripe.payment.cancel`.
pub async fn cancel(session: Session) -> laravel::Result<Response> {
    to_cart(&session, trans("stripe::app.response.payment-cancelled", &[]))
}

/// `stripe.webhook`.
pub async fn webhook(request: Request) -> laravel::Result<Response> {
    let payload = request
        .content()
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .unwrap_or_default();

    let Some(event) = Stripe
        .construct_webhook_event(&payload, request.header("stripe-signature"))
        .await?
    else {
        return Ok(json(StatusCode::BAD_REQUEST, json!({ "status": "invalid_signature" })));
    };

    let object = event.data.object;

    let status = match event.r#type.as_str() {
        "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
            match serde_json::from_value::<CheckoutSession>(object) {
                Ok(checkout_session) => settle_session(&checkout_session).await,
                Err(error) => Err(error.into()),
            }
        }
        "charge.refunded" => record_refund(&object).await,
        "charge.dispute.created" | "charge.dispute.closed" => record_dispute(&event.r#type, &object).await,
        _ => Ok("ignored"),
    };

    match status {
        Ok(status) => Ok(json(StatusCode::OK, json!({ "status": status }))),
        Err(error) => {
            laravel::report(error);
            Ok(json(StatusCode::INTERNAL_SERVER_ERROR, json!({ "status": "error" })))
        }
    }
}

/// `settleSession($session)`.
async fn settle_session(checkout_session: &CheckoutSession) -> laravel::Result<&'static str> {
    if checkout_session.payment_status.as_deref() != Some("paid") {
        return Ok("payment_not_confirmed");
    }

    Ok(if place_order(checkout_session).await?.is_some() {
        "order_placed"
    } else {
        "order_not_placed"
    })
}

/// `$session->metadata->cart_id`.
fn metadata_cart_id(checkout_session: &CheckoutSession) -> Option<u32> {
    crate::product::data::to_number(&checkout_session.metadata["cart_id"])
        .map(|id| id.trunc() as u32)
        .filter(|id| *id != 0)
}

/// `placeOrder($session)`: the order of the session's cart, placed once under a lock, when the
/// cart still totals what Stripe charged.
async fn place_order(checkout_session: &CheckoutSession) -> laravel::Result<Option<Order>> {
    let Some(cart_id) = metadata_cart_id(checkout_session) else {
        return Ok(None);
    };

    cache::lock(&format!("stripe.order.{cart_id}"), 30.seconds())?
        .block(10.seconds())
        .get(async || place_order_locked(cart_id, checkout_session).await)
        .await
}

async fn place_order_locked(cart_id: u32, checkout_session: &CheckoutSession) -> laravel::Result<Option<Order>> {
    if let Some(order) = order_of_cart(cart_id).await? {
        return Ok(Some(order));
    }

    let Some((facade, model)) = collect_cart(cart_id).await? else {
        return Ok(None);
    };

    if !cart_still_totals(&model, checkout_session) {
        return Ok(None);
    }

    let payment_data = json!({
        "stripe_session_id": checkout_session.id,
        "stripe_payment_intent_id": checkout_session.payment_intent,
        "stripe_payment_status": checkout_session.payment_status,
    });

    let order = create_processing_order(&model, payment_data.clone()).await?;

    if order.can_invoice().await? {
        let invoice = invoice(&order).await?;
        let method = payment_method(&order).await?;

        create!(OrderTransaction {
            transaction_id: checkout_session.payment_intent.clone().unwrap_or_default(),
            status: checkout_session.payment_status.clone(),
            r#type: method.clone(),
            payment_method: method,
            order_id: order.id,
            invoice_id: invoice.id,
            amount: order.base_grand_total.clone(),
            data: Some(payment_data),
        })
        .await?;
    }

    facade.deactivate_cart().await?;

    Ok(Some(order))
}

/// `cartStillTotals($cart, $session)`: the cart totals what the session's metadata noted.
fn cart_still_totals(cart: &CartModel, checkout_session: &CheckoutSession) -> bool {
    let total = &checkout_session.metadata["base_grand_total"];

    if total.is_null() {
        return true;
    }

    let total = crate::product::data::to_number(total).unwrap_or(0.0);

    php::round(total, 4) == php::round(float_or_zero(cart.base_grand_total.as_ref()), 4)
}

/// `recordRefund($charge)`: what Stripe refunded beyond the order's refunds, as a full refund of
/// what is left or an adjustment.
async fn record_refund(charge: &Value) -> laravel::Result<&'static str> {
    let Some(order) = resolve_order(charge["payment_intent"].as_str()).await? else {
        return Ok("order_not_found");
    };

    cache::lock(&format!("stripe.refund.{}", order.id), 30.seconds())?
        .block(10.seconds())
        .get(async || record_refund_locked(order.id, charge).await)
        .await
}

async fn record_refund_locked(order_id: u32, charge: &Value) -> laravel::Result<&'static str> {
    let order = Order::find_or_fail(order_id).await?;
    let core = core::load().await?;

    let refunded = Stripe
        .from_stripe_amount(
            charge["amount_refunded"].as_i64().unwrap_or_default(),
            charge["currency"].as_str().unwrap_or_default(),
        )
        .await?;

    let invoiced = float_or_zero(order.base_grand_total_invoiced.as_ref());
    let already_refunded = float_or_zero(order.base_grand_total_refunded.as_ref());
    let remaining = php::round(invoiced - already_refunded, 4);

    let amount = php::round((refunded - already_refunded).min(remaining), 4);

    if amount <= 0.0 {
        return Ok("refund_already_recorded");
    }

    let is_full_refund = charge["refunded"].as_bool().unwrap_or_default() || amount >= remaining;

    let refund = if is_full_refund {
        prepare_full_refund_data(&order, amount).await?
    } else {
        NewRefundItems {
            items: Vec::new(),
            shipping: 0.0,
            adjustment_refund: amount,
            adjustment_fee: 0.0,
        }
    };

    refunds::create(NewRefund {
        order_id: order.id,
        refund,
    })
    .await?;

    add_comment(
        &order,
        &trans(
            "stripe::app.webhook.refund-recorded",
            &[
                ("amount", &core.format_base_price(Some(amount))),
                ("total", &core.format_base_price(Some(refunded))),
            ],
        ),
    )
    .await?;

    Ok("refund_recorded")
}

/// `prepareFullRefundData($order, $amount)`: every item and the shipping left to refund, the
/// difference from the amount as an adjustment.
async fn prepare_full_refund_data(order: &Order, amount: f64) -> laravel::Result<NewRefundItems> {
    let items: Vec<OrderItem> = order.items().get().await?;

    let mut data = NewRefundItems {
        items: items
            .iter()
            .filter(|item| item.qty_to_refund() > 0)
            .map(|item| (item.id, item.qty_to_refund()))
            .collect(),
        shipping: (float_or_zero(order.base_shipping_invoiced.as_ref())
            - float_or_zero(order.base_shipping_refunded.as_ref()))
        .max(0.0),
        adjustment_refund: 0.0,
        adjustment_fee: 0.0,
    };

    let total = refund_summary_grand_total(&data, order, &items);

    data.adjustment_refund = php::round(amount - total, 4).max(0.0);
    data.adjustment_fee = php::round(total - amount, 4).max(0.0);

    Ok(data)
}

/// `RefundRepository::getOrderItemsRefundSummary($data, $orderId)['grand_total']['price']`.
fn refund_summary_grand_total(data: &NewRefundItems, order: &Order, items: &[OrderItem]) -> f64 {
    let (mut subtotal, mut discount, mut tax) = (0.0, 0.0, 0.0);

    for (item_id, qty) in &data.items {
        if *qty == 0 {
            continue;
        }

        let Some(item) = items.iter().find(|item| item.id == *item_id) else {
            continue;
        };

        let qty = f64::from(*qty);
        let qty_ordered = f64::from(item.qty_ordered.unwrap_or(0));

        subtotal += float(&item.base_price) * qty;
        discount += float_or_zero(item.base_discount_amount.as_ref()) / qty_ordered * qty;
        tax += float_or_zero(item.base_tax_amount.as_ref()) / qty_ordered * qty;
    }

    let shipping_invoiced = float_or_zero(order.base_shipping_invoiced.as_ref());
    if shipping_invoiced != 0.0 {
        tax += float(&order.base_shipping_tax_amount) / shipping_invoiced * data.shipping;
    }

    subtotal + tax + data.shipping + data.adjustment_refund - data.adjustment_fee - discount
}

/// `recordDispute($type, $dispute)`: a comment on the order for the dispute, once.
async fn record_dispute(event_type: &str, dispute: &Value) -> laravel::Result<&'static str> {
    let Some(order) = resolve_order(dispute["payment_intent"].as_str()).await? else {
        return Ok("order_not_found");
    };

    let core = core::load().await?;
    let id = display(&dispute["id"]);

    let comment = if event_type == "charge.dispute.created" {
        let amount = Stripe
            .from_stripe_amount(
                dispute["amount"].as_i64().unwrap_or_default(),
                dispute["currency"].as_str().unwrap_or_default(),
            )
            .await?;

        trans(
            "stripe::app.webhook.dispute-opened",
            &[
                ("amount", &core.format_base_price(Some(amount))),
                ("reason", &display(&dispute["reason"]).replace('_', " ")),
                ("id", &id),
            ],
        )
    } else {
        trans(
            "stripe::app.webhook.dispute-closed",
            &[("status", &display(&dispute["status"]).replace('_', " ")), ("id", &id)],
        )
    };

    Ok(if add_comment(&order, &comment).await? {
        "dispute_recorded"
    } else {
        "dispute_already_recorded"
    })
}

/// `resolveOrder($paymentIntentId)`: the order the payment intent paid for, placed from its paid
/// checkout session when the success leg never ran.
async fn resolve_order(payment_intent_id: Option<&str>) -> laravel::Result<Option<Order>> {
    let Some(payment_intent_id) = payment_intent_id.filter(|id| !id.is_empty()) else {
        return Ok(None);
    };

    let transaction = OrderTransaction::query()
        .filter(OrderTransaction::transaction_id.eq(payment_intent_id))
        .filter(OrderTransaction::payment_method.eq("stripe"))
        .first()
        .await?;

    if let Some(transaction) = transaction {
        return Order::find(transaction.order_id).await;
    }

    let Some(checkout_session) = Stripe.find_checkout_session(payment_intent_id).await? else {
        return Ok(None);
    };

    if checkout_session.payment_status.as_deref() != Some("paid") {
        return Ok(None);
    }

    place_order(&checkout_session).await
}

fn to_cart(session: &Session, message: String) -> laravel::Result<Response> {
    flash_and_redirect(session, "error", message, "shop.checkout.cart.index")
}
