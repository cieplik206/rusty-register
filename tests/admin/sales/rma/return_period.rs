//! The orders an admin may file a return for: `OrderRMADataGrid`'s
//! `dateDiff(now(), order_items.created_at) <= order_items.rma_return_period`, in calendar days of
//! the application timezone, read from the application clock.

use app::models::sales::Order;
use app::support::php;
use laravel::testing::prelude::*;
use laravel::time::{ZonedDateTime, civil};
use serde_json::json;

use crate::sales::datagrid;
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::{admin_session, login_as_admin, route};

/// A moment on the application's wall clock.
fn local(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> laravel::Result<ZonedDateTime> {
    Ok(civil::date(year, month, day)
        .at(hour, minute, second, 0)
        .in_tz(&php::timezone())?)
}

/// An order in the given status with one item returnable for `days`.
async fn order_returnable_for(status: &str, days: i64) -> laravel::Result<Order> {
    create_order(
        json!({ "status": status }),
        vec![OrderItemEntry::with(None, json!({ "rma_return_period": days }))],
        None,
    )
    .await
}

/// `getJson(route('admin.sales.rma.requests.create'), ['X-Requested-With' => 'XMLHttpRequest'])`:
/// the ids of the orders the grid offers.
async fn returnable_order_ids(app: &Application) -> laravel::Result<Vec<u64>> {
    let admin = login_as_admin().await?;

    let response = datagrid(app.get(route("admin.sales.rma.requests.create")))
        .with_session(admin_session(&admin))
        .await;
    response.assert_ok();

    Ok(response.json()["records"]
        .as_array()
        .map(|records| records.iter().filter_map(|record| record["id"].as_u64()).collect())
        .unwrap_or_default())
}

#[laravel::test]
async fn should_offer_an_order_through_the_last_day_of_its_return_period_and_not_after(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(local(2026, 3, 1, 10, 0, 0)?);

    let order = order_returnable_for(Order::STATUS_COMPLETED, 7).await?;
    let fraud = order_returnable_for(Order::STATUS_FRAUD, 7).await?;

    app.travel_to(local(2026, 3, 8, 23, 59, 59)?);

    let offered = returnable_order_ids(&app).await?;
    assert!(
        offered.contains(&u64::from(order.id)),
        "day 7 of 7 is still offered: {offered:?}"
    );
    assert!(
        !offered.contains(&u64::from(fraud.id)),
        "a fraud order is never offered: {offered:?}"
    );

    app.travel_to(local(2026, 3, 9, 0, 0, 0)?);

    let offered = returnable_order_ids(&app).await?;
    assert!(
        !offered.contains(&u64::from(order.id)),
        "day 8 of 7 is not offered: {offered:?}"
    );
    Ok(())
}

#[laravel::test]
async fn should_count_the_return_period_in_the_calendar_days_of_the_application_timezone(
    app: Application,
) -> laravel::Result<()> {
    // Just after midnight on the application's clock, while UTC is still on the day before.
    let ordered_at = local(2026, 3, 2, 1, 0, 0)?;
    assert_ne!(ordered_at.date(), ordered_at.in_tz("UTC")?.date());

    app.travel_to(ordered_at);

    let order = order_returnable_for(Order::STATUS_PROCESSING, 1).await?;

    app.travel_to(local(2026, 3, 3, 23, 59, 59)?);

    let offered = returnable_order_ids(&app).await?;
    assert!(
        offered.contains(&u64::from(order.id)),
        "one local day later is still offered: {offered:?}"
    );

    app.travel_to(local(2026, 3, 4, 0, 0, 0)?);

    let offered = returnable_order_ids(&app).await?;
    assert!(
        !offered.contains(&u64::from(order.id)),
        "two local days later is not offered: {offered:?}"
    );
    Ok(())
}
