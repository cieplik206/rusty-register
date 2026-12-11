//! The ordered items whose return period has not run out: `dateDiff(now(), order_items.created_at)
//! <= order_items.rma_return_period`, in calendar days of the application timezone, read from the
//! application clock.

use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::{ZonedDateTime, civil};
use rusty_register_rma::return_period::{is_still_returnable, within_return_period};

use crate::support;

/// An application timezone ahead of UTC.
const TIMEZONE: &str = "Asia/Kolkata";

/// A moment on the application's wall clock.
fn local(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> laravel::Result<ZonedDateTime> {
    Ok(civil::date(year, month, day)
        .at(hour, minute, second, 0)
        .in_tz(TIMEZONE)?)
}

/// The ids of the ordered items still within their return period at the application clock.
async fn returnable_item_ids() -> laravel::Result<Vec<u32>> {
    let now = laravel::now().in_tz(TIMEZONE)?;

    db::table("order_items")
        .filter(within_return_period(&now, TIMEZONE))
        .pluck("id")
        .await
}

#[laravel::test(app = support::create)]
async fn should_keep_an_item_through_the_last_day_of_its_return_period_and_not_after(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(local(2026, 3, 1, 10, 0, 0)?);

    let order_id = support::order("completed").await?;
    let item_id = support::order_item(order_id, 1, Some(7)).await?;

    app.travel_to(local(2026, 3, 8, 23, 59, 59)?);
    assert!(returnable_item_ids().await?.contains(&item_id), "day 7 of 7 is kept");

    app.travel_to(local(2026, 3, 9, 0, 0, 0)?);
    assert!(
        !returnable_item_ids().await?.contains(&item_id),
        "day 8 of 7 is not kept"
    );
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_count_the_return_period_in_the_calendar_days_of_the_application_timezone(
    app: Application,
) -> laravel::Result<()> {
    // Just after midnight on the application's clock, while UTC is still on the day before.
    let ordered_at = local(2026, 3, 2, 1, 0, 0)?;
    assert_ne!(ordered_at.date(), ordered_at.in_tz("UTC")?.date());

    app.travel_to(ordered_at);

    let order_id = support::order("processing").await?;
    let item_id = support::order_item(order_id, 1, Some(1)).await?;

    app.travel_to(local(2026, 3, 3, 23, 59, 59)?);
    assert!(
        returnable_item_ids().await?.contains(&item_id),
        "one local day later is kept"
    );

    app.travel_to(local(2026, 3, 4, 0, 0, 0)?);
    assert!(
        !returnable_item_ids().await?.contains(&item_id),
        "two local days later is not kept"
    );
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_never_keep_an_item_without_a_return_period(app: Application) -> laravel::Result<()> {
    app.travel_to(local(2026, 3, 1, 10, 0, 0)?);

    let order_id = support::order("completed").await?;
    let item_id = support::order_item(order_id, 1, None).await?;

    assert!(!returnable_item_ids().await?.contains(&item_id));
    Ok(())
}

#[test]
fn should_let_an_item_be_returned_through_the_last_moment_of_its_window() -> laravel::Result<()> {
    let ordered_at = local(2026, 3, 1, 10, 0, 0)?;
    let last_moment = ordered_at.plus(7.days());

    assert!(is_still_returnable(ordered_at.timestamp(), 7, last_moment.timestamp()));
    assert!(!is_still_returnable(
        ordered_at.timestamp(),
        7,
        last_moment.plus(1.second()).timestamp()
    ));
    Ok(())
}
