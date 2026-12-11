//! A withdrawal as the receipt and its email read it: its columns, its `order`, and its received
//! and refunded times in UTC (`$withdrawal->received_at->copy()->setTimezone('UTC')->format(..)`),
//! which the converted templates read as `received_at_utc` and `refunded_at_utc`.

use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::Order;
use crate::support::php;

/// `$time->copy()->setTimezone('UTC')->format('d M Y, H:i')`.
fn utc(time: &Timestamp) -> String {
    php::date("d M Y, H:i", &time.in_tz("UTC").expect("UTC is a time zone"))
}

pub async fn withdrawal_data(withdrawal: &Withdrawal) -> laravel::Result<Value> {
    with_order(withdrawal, Order::find(withdrawal.order_id).await?.as_ref())
}

/// The withdrawal with the `order` its caller loaded.
pub fn with_order(withdrawal: &Withdrawal, order: Option<&Order>) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(withdrawal)?;

    data["order"] = serde_json::to_value(order)?;
    data["received_at_utc"] = utc(&withdrawal.received_at).into();
    data["refunded_at_utc"] = withdrawal.refunded_at.as_ref().map(utc).into();

    Ok(data)
}
