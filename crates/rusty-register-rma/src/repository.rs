//! Port of `packages/Webkul/RMA/src/Repositories`: what a return request may still do and the
//! reasons a resolution offers.

use laravel::db::{self, col};
use laravel::time::{Timestamp, ToSpan};

use crate::enums::DefaultRmaStatus;
use crate::models::{RMA, RMAItem, RMAReason, RMAReasonResolution};

/// The statuses a request can no longer be closed or canceled from.
const FINAL_STATUSES: [DefaultRmaStatus; 5] = [
    DefaultRmaStatus::ReceivedPackage,
    DefaultRmaStatus::Solved,
    DefaultRmaStatus::ItemCanceled,
    DefaultRmaStatus::Declined,
    DefaultRmaStatus::Canceled,
];

/// `Order::STATUS_CANCELED` and `Order::STATUS_CLOSED`: the orders whose requests stay as they are.
const SETTLED_ORDER_STATUSES: [&str; 2] = ["canceled", "closed"];

fn is_final(status_id: u32) -> bool {
    FINAL_STATUSES.iter().any(|status| status.value() == status_id)
}

/// `canCloseRma($rma)`: a request in a status still open, on an order neither canceled nor closed.
pub async fn can_close_rma(rma: &RMA) -> laravel::Result<bool> {
    let Some(status_id) = rma.rma_status_id.filter(|status_id| *status_id != 0) else {
        return Ok(false);
    };

    if is_final(status_id) {
        return Ok(false);
    }

    let order_status: Option<String> = db::table("orders")
        .filter(col("id").eq(rma.order_id))
        .value::<Option<String>>("status")
        .await?
        .flatten();

    Ok(!order_status.is_some_and(|status| SETTLED_ORDER_STATUSES.contains(&status.as_str())))
}

/// The store's `sales.rma.setting.allowed_new_rma_request_for_*` switches.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReopenSettings {
    pub cancelled_requests: bool,
    pub declined_requests: bool,
}

/// `canReopenRma($rma)`: a canceled or declined request, while the store takes new requests for
/// such.
pub fn can_reopen_rma(rma: &RMA, settings: ReopenSettings) -> bool {
    let status_id = rma.rma_status_id.unwrap_or_default();

    (status_id == DefaultRmaStatus::Canceled.value() && settings.cancelled_requests)
        || (status_id == DefaultRmaStatus::Declined.value() && settings.declined_requests)
}

/// `canCancelRma($rma)`: a request in a status still open. The listing passes its row, so this
/// reads the status alone.
pub fn can_cancel_rma(rma_status_id: Option<u32>) -> bool {
    match rma_status_id.filter(|status_id| *status_id != 0) {
        Some(status_id) => !is_final(status_id),
        None => false,
    }
}

/// `$rma->item`.
pub async fn item(rma: &RMA) -> laravel::Result<Option<RMAItem>> {
    RMAItem::query().filter(RMAItem::rma_id.eq(rma.id)).first().await
}

/// `$time->addDays($days)->isPast()`.
fn is_past_after_days(time: Option<Timestamp>, days: i64) -> bool {
    let time = time.unwrap_or_else(|| laravel::now().timestamp());

    time.checked_add((days * 24).hours())
        .is_ok_and(|expires| expires < laravel::now().timestamp())
}

/// The columns of an ordered item its return period is counted from.
#[derive(db::FromRow)]
struct OrderedItem {
    created_at: Option<Timestamp>,
    rma_return_period: Option<i32>,
}

/// `isRmaExpired($rma)`: the return period of the ordered item ran out, or, for an item without
/// one, the store's default number of days since the request. `default_allow_days` reads
/// `sales.rma.setting.default_allow_days`, and only such an item asks for it.
pub async fn is_rma_expired(
    rma: &RMA,
    default_allow_days: impl AsyncFnOnce() -> laravel::Result<i64>,
) -> laravel::Result<bool> {
    let order_item = match item(rma).await?.and_then(|item| item.order_item_id) {
        Some(order_item_id) => {
            db::table("order_items")
                .select(["created_at", "rma_return_period"])
                .filter(col("id").eq(order_item_id))
                .first::<OrderedItem>()
                .await?
        }
        None => None,
    };

    match order_item {
        Some(OrderedItem {
            created_at,
            rma_return_period: Some(return_period),
        }) => Ok(is_past_after_days(created_at, i64::from(return_period))),
        _ => Ok(is_past_after_days(rma.created_at, default_allow_days().await?)),
    }
}

/// `RMAReasonRepository::getRMAReasonsByResolutionType($resolutionType)`: the enabled reasons
/// offered for the resolution.
pub async fn reasons_by_resolution_type(resolution_type: &str) -> laravel::Result<Vec<RMAReason>> {
    let reason_ids: Vec<u32> = RMAReasonResolution::query()
        .filter(RMAReasonResolution::resolution_type.eq(resolution_type))
        .pluck(RMAReasonResolution::rma_reason_id)
        .await?;

    RMAReason::query()
        .filter(RMAReason::id.is_in(reason_ids))
        .filter(RMAReason::status.eq(true))
        .get()
        .await
}
