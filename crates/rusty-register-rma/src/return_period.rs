//! The return period of an ordered item (`order_items.rma_return_period`, in days), as the listings
//! of returnable orders and `Helper::getOrderItems` count it.

use laravel::db;
use laravel::time::{Timestamp, ToSpan, ZonedDateTime};

/// `db_grammar()->dateDiff($g->now(), "order_items.created_at") <= order_items.rma_return_period`:
/// the ordered items whose return period, in calendar days, has not run out. Bagisto stores local
/// times and counts the days to the database's `NOW()`; this port stores UTC, so the item's time is
/// shifted into the application timezone and today's date comes from `now`, the application clock
/// in that timezone.
pub fn within_return_period(now: &ZonedDateTime, timezone: &str) -> db::Raw {
    let today = now.date().to_string();

    db::raw!(
        "(CAST({today} AS DATE) - CAST(order_items.created_at AT TIME ZONE 'UTC' AT TIME ZONE {timezone} AS DATE)) <= order_items.rma_return_period"
    )
}

/// `$orderItem->created_at->addDays($returnWindow) >= $today`: whether an item ordered at
/// `created_at` may still be returned at `today`, `Helper::getOrderItems`'s reading of the period.
pub fn is_still_returnable(created_at: Timestamp, return_window_days: i64, today: Timestamp) -> bool {
    created_at
        .checked_add((return_window_days * 24).hours())
        .is_ok_and(|last_date| last_date >= today)
}
