//! `Webkul\Shop\Http\Controllers\EUWithdrawalController`: the guest's withdrawal, reached through a
//! signed link mailed to the order's address.

use crate::support::views::composed as view;
use laravel::mail;
use laravel::prelude::*;
use laravel::url::temporary_signed_route;
use serde_json::json;

use super::customers::eu_withdrawals::{enabled_for_order, reason_text, validate_withdrawal};
use super::input;
use crate::eu_withdrawal::service::{find_for_order, submit};
use crate::http::validation::validate;
use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::Order;
use crate::shop::mail::customer::GuestWithdrawalLink;
use crate::support::core::{self, config::display, config::is_truthy};
use crate::support::routes;
use crate::support::translator;
use crate::support::views::withdrawal_data::withdrawal_data;

/// Whether withdrawals are on for the current channel.
async fn enabled_for_current_channel() -> laravel::Result<bool> {
    let core = core::load().await?;

    Ok(is_truthy(&core.config_data_in(
        "sales.eu_withdrawal.general.enabled",
        core.current_channel_code(),
        None,
    )))
}

/// `shop.eu_withdrawal.guest.lookup`.
pub async fn lookup_form() -> laravel::Result<Response> {
    if !enabled_for_current_channel().await? {
        return Err(laravel::abort(404));
    }

    Ok(view("shop.eu-withdrawals.lookup", ()).into_response())
}

/// `shop.eu_withdrawal.guest.lookup.submit`: mails the signed link when a guest order matches,
/// and answers the same either way.
pub async fn lookup_submit(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate(
        &input,
        &[
            ("order_increment_id", "required|max:50"),
            ("email", "required|email|max:191"),
        ],
    )
    .await?;

    if !enabled_for_current_channel().await? {
        return Err(laravel::abort(404));
    }

    let mut query = Order::query()
        .filter(Order::increment_id.eq(display(&input["order_increment_id"])))
        .filter(Order::customer_email.eq(Some(display(&input["email"]))))
        .filter(Order::is_guest.eq(Some(true)));

    if let Some(channel) = core::current().current_channel() {
        query = query.filter(Order::channel_id.eq(Some(channel.id)));
    }

    if let Some(order) = query.first().await?
        && enabled_for_order(&order).await?
    {
        let signed_url = temporary_signed_route(guest_create, 24.hours(), order.id)?;

        let link = GuestWithdrawalLink {
            to_email: order.customer_email.clone().unwrap_or_default(),
            signed_url,
            order_increment_id: order.increment_id.clone(),
        };

        if let Err(error) = mail::queue(link).await {
            tracing::error!(error = %error, "EU withdrawal guest-link email failed");
        }
    }

    session.flash("lookup_sent", true);

    Ok(routes::redirect("shop.eu_withdrawal.guest.lookup")?.into_response())
}

/// `loadGuestOrderOrAbort($orderId)`.
async fn guest_order(order_id: u32) -> laravel::Result<Order> {
    let order = Order::find(order_id).await?.ok_or_else(|| laravel::abort(404))?;

    if !order.is_guest.unwrap_or_default() || !enabled_for_order(&order).await? {
        return Err(laravel::abort(404));
    }

    Ok(order)
}

fn redirect_to_confirmation(withdrawal: &Withdrawal) -> laravel::Result<Response> {
    Ok(Redirect::to(temporary_signed_route(
        guest_confirmation,
        24.hours(),
        withdrawal.uuid.clone(),
    )?)
    .into_response())
}

/// `shop.eu_withdrawal.guest.create`.
pub async fn guest_create(Params(order_id): Params<u32>) -> laravel::Result<Response> {
    let order = guest_order(order_id).await?;

    if let Some(existing) = find_for_order(order.id).await? {
        return redirect_to_confirmation(&existing);
    }

    Ok(view(
        "shop.eu-withdrawals.form",
        json!({
            "order": order,
            "isGuest": true,
            "formUrl": temporary_signed_route(guest_store, 24.hours(), order.id)?,
        }),
    )
    .into_response())
}

/// `shop.eu_withdrawal.guest.store`.
pub async fn guest_store(Params(order_id): Params<u32>) -> laravel::Result<Response> {
    let input = input();
    validate_withdrawal(&input).await?;

    let order = guest_order(order_id).await?;

    let withdrawal = submit(&order, reason_text(&input), &translator::locale()).await?;

    redirect_to_confirmation(&withdrawal)
}

/// `shop.eu_withdrawal.guest.confirmation`.
pub async fn guest_confirmation(Params(uuid): Params<String>) -> laravel::Result<Response> {
    let withdrawal = Withdrawal::query()
        .filter(Withdrawal::uuid.eq(uuid))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(view(
        "shop.eu-withdrawals.confirmation",
        json!({
            "withdrawal": withdrawal_data(&withdrawal).await?,
            "isGuest": true,
        }),
    )
    .into_response())
}
