//! `Webkul\Shop\Http\Controllers\Customer\Account\EUWithdrawalController`: a customer withdraws
//! from one of their orders, and sees the receipt.

use crate::support::views::composed as view;
use laravel::prelude::*;
use serde_json::json;

use super::super::input;
use super::signed_in_customer;
use crate::eu_withdrawal::service::{find_for_order, submit};
use crate::http::validation::validate;
use crate::models::core::Channel;
use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::Order;
use crate::support::core::{self, config::display, config::is_truthy};
use crate::support::routes;
use crate::support::translator;
use crate::support::views::withdrawal_data::withdrawal_data;

/// `StoreWithdrawalRequest::rules`.
pub async fn validate_withdrawal(input: &serde_json::Value) -> laravel::Result<()> {
    validate(input, &[("reason_text", "nullable|string|max:5000")]).await
}

/// `$request->input('reason_text')`.
pub fn reason_text(input: &serde_json::Value) -> Option<String> {
    match &input["reason_text"] {
        serde_json::Value::Null => None,
        value => Some(display(value)),
    }
}

/// Whether withdrawals are on for the order's channel
/// (`getConfigData('sales.eu_withdrawal.general.enabled', optional($order->channel)->code)`).
pub async fn enabled_for_order(order: &Order) -> laravel::Result<bool> {
    let channel_code = match order.channel_id {
        Some(id) => Channel::find(id).await?.map(|channel| channel.code),
        None => None,
    };

    Ok(is_truthy(&core::load().await?.config_data_in(
        "sales.eu_withdrawal.general.enabled",
        channel_code.as_deref(),
        None,
    )))
}

/// `ownedOrAbort($orderId)` and `ensureChannelEnabledOrAbort($order)`.
async fn owned_order(session: &Session, order_id: u32) -> laravel::Result<Order> {
    let customer = signed_in_customer(session).await?;

    let order = Order::query()
        .filter(Order::id.eq(order_id))
        .filter(Order::customer_id.eq(Some(customer.id)))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    if !enabled_for_order(&order).await? {
        return Err(laravel::abort(404));
    }

    Ok(order)
}

fn redirect_to_receipt(withdrawal: &Withdrawal) -> laravel::Result<Response> {
    Ok(Redirect::to(routes::url(
        "shop.customers.account.eu_withdrawal.show",
        vec![withdrawal.uuid.clone().into()],
    )?)
    .into_response())
}

/// `shop.customers.account.eu_withdrawal.create`.
pub async fn create(session: Session, Params(order_id): Params<u32>) -> laravel::Result<Response> {
    let order = owned_order(&session, order_id).await?;

    if let Some(existing) = find_for_order(order.id).await? {
        return redirect_to_receipt(&existing);
    }

    Ok(view(
        "shop.customers.account.eu-withdrawals.form",
        json!({
            "order": order,
            "isGuest": false,
            "formUrl": routes::url("shop.customers.account.eu_withdrawal.store", vec![order.id.into()])?,
        }),
    )
    .into_response())
}

/// `shop.customers.account.eu_withdrawal.store`.
pub async fn store(session: Session, Params(order_id): Params<u32>) -> laravel::Result<Response> {
    let input = input();
    validate_withdrawal(&input).await?;

    let order = owned_order(&session, order_id).await?;

    let withdrawal = submit(&order, reason_text(&input), &translator::locale()).await?;

    redirect_to_receipt(&withdrawal)
}

/// `shop.customers.account.eu_withdrawal.show`.
pub async fn show(session: Session, Params(uuid): Params<String>) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let withdrawal = Withdrawal::query()
        .filter(Withdrawal::uuid.eq(uuid))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let order = Order::find(withdrawal.order_id).await?;
    if !order.is_some_and(|order| order.customer_id == Some(customer.id)) {
        return Err(laravel::abort(404));
    }

    Ok(view(
        "shop.customers.account.eu-withdrawals.confirmation",
        json!({
            "withdrawal": withdrawal_data(&withdrawal).await?,
            "isGuest": false,
        }),
    )
    .into_response())
}
