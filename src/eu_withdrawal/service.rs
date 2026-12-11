//! Port of `Webkul\EUWithdrawal\Services\WithdrawalService` and `WithdrawalRepository::findForOrder`.

use laravel::cache;
use laravel::db;
use laravel::event::Event;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::Order;

/// `Webkul\EUWithdrawal\Events\WithdrawalReceived`: a withdrawal was recorded.
#[derive(Event)]
pub struct WithdrawalReceived {
    pub withdrawal: Withdrawal,
}

/// `WithdrawalRepository::findForOrder($orderId)`.
pub async fn find_for_order(order_id: u32) -> laravel::Result<Option<Withdrawal>> {
    Withdrawal::query()
        .filter(Withdrawal::order_id.eq(order_id))
        .first()
        .await
}

/// `submit($order, $reasonText, $locale)`: records the order's withdrawal once, under a lock on
/// the order; a second submission answers with the first.
pub async fn submit(order: &Order, reason_text: Option<String>, locale: &str) -> laravel::Result<Withdrawal> {
    let lock = cache::lock(&format!("eu-withdraw-order-{}", order.id), 5.seconds())?;

    lock.block(5.seconds()).await?;

    let recorded = record(order, reason_text, locale).await;

    lock.release().await?;

    let (withdrawal, created) = recorded?;

    if !created {
        return Ok(withdrawal);
    }

    WithdrawalReceived {
        withdrawal: withdrawal.clone(),
    }
    .dispatch()
    .await?;

    Withdrawal::find(withdrawal.id)
        .await?
        .ok_or_else(|| laravel::Error::msg("the withdrawal vanished"))
}

/// The order's withdrawal, and whether this call created it.
async fn record(order: &Order, reason_text: Option<String>, locale: &str) -> laravel::Result<(Withdrawal, bool)> {
    if let Some(existing) = find_for_order(order.id).await? {
        return Ok((existing, false));
    }

    let reason_text = reason_text.map(|text| text.chars().take(5000).collect::<String>());
    let order = order.clone();
    let locale = locale.to_owned();

    let withdrawal = db::transaction(async move |_| {
        create!(Withdrawal {
            uuid: laravel::str::uuid().to_string(),
            order_id: order.id,
            customer_id: order.customer_id,
            is_guest: order.is_guest.unwrap_or_default(),
            customer_email: order.customer_email.clone().unwrap_or_default(),
            channel_id: order.channel_id.unwrap_or_default(),
            locale: locale,
            reason_text: reason_text,
            received_at: laravel::now(),
            status: Withdrawal::STATUS_RECEIVED,
        })
        .await
    })
    .await?;

    Ok((withdrawal, true))
}
