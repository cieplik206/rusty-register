//! The part of `packages/Webkul/RMA/src/Helpers/Helper.php` that reads return requests alone: what
//! the returns of an ordered item hold back.

use laravel::db::{self, col};

use crate::enums::DefaultRmaStatus;
use crate::models::{RMA, RMAItem};

/// `Helper::REFUND_EXCLUDED_STATUSES`: the statuses whose returns no longer hold a refund back.
const REFUND_EXCLUDED_STATUSES: [DefaultRmaStatus; 5] = [
    DefaultRmaStatus::ReceivedPackage,
    DefaultRmaStatus::Declined,
    DefaultRmaStatus::Canceled,
    DefaultRmaStatus::Solved,
    DefaultRmaStatus::ItemCanceled,
];

/// The return items of an order item, each with its return's status.
async fn rma_items_of(order_item_id: u32) -> laravel::Result<Vec<(RMAItem, Option<u32>)>> {
    let mut items = Vec::new();

    for item in RMAItem::query()
        .filter(RMAItem::order_item_id.eq(Some(order_item_id)))
        .get()
        .await?
    {
        let status = match item.rma_id {
            Some(rma_id) => RMA::find(rma_id).await?.and_then(|rma| rma.rma_status_id),
            None => None,
        };

        items.push((item, status));
    }

    Ok(items)
}

/// What `getRemainingQtyAfterRMA` finds for an ordered item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemainingQty {
    /// The quantity ordered less what the returns hold.
    pub remaining: i64,
    /// The quantity held by returns neither declined nor canceled.
    pub in_returns: i64,
}

/// `getRemainingQtyAfterRMA($orderItemId)`: the quantity ordered less what open returns hold, or
/// `None` for an order item that doesn't exist.
pub async fn remaining_qty_after_rma(order_item_id: u32) -> laravel::Result<Option<RemainingQty>> {
    let Some(qty_ordered) = db::table("order_items")
        .filter(col("id").eq(order_item_id))
        .value::<Option<i32>>("qty_ordered")
        .await?
    else {
        return Ok(None);
    };

    let in_returns: i64 = rma_items_of(order_item_id)
        .await?
        .iter()
        .filter(|(_, status)| {
            !matches!(
                status,
                Some(status) if *status == DefaultRmaStatus::Declined.value()
                    || *status == DefaultRmaStatus::Canceled.value()
            )
        })
        .map(|(item, _)| i64::from(item.quantity))
        .sum();

    Ok(Some(RemainingQty {
        remaining: i64::from(qty_ordered.unwrap_or(0)) - in_returns,
        in_returns,
    }))
}

/// `canRefundAfterRMA($orderItemId)`: whether the item has returns, all of them past holding a
/// refund back.
pub async fn can_refund_after_rma(order_item_id: u32) -> laravel::Result<bool> {
    let items = rma_items_of(order_item_id).await?;

    Ok(!items.is_empty()
        && items.iter().all(|(_, status)| {
            status.is_some_and(|status| {
                REFUND_EXCLUDED_STATUSES
                    .iter()
                    .any(|excluded| excluded.value() == status)
            })
        }))
}
