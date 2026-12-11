//! The orders a customer may still file a return for: `OrderDataGrid`'s
//! `dateDiff(now(), order_items.created_at) <= order_items.rma_return_period`, in calendar days of
//! the application timezone, read from the application clock.

use app::models::customer::Customer;
use app::models::sales::Order;
use app::support::php;
use laravel::testing::prelude::*;
use laravel::time::{ZonedDateTime, civil};
use serde_json::json;

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::route;
use crate::support::shop::Shopper;

/// A moment on the application's wall clock.
fn local(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> laravel::Result<ZonedDateTime> {
    Ok(civil::date(year, month, day)
        .at(hour, minute, second, 0)
        .in_tz(&php::timezone())?)
}

/// An order of the customer, in the given status, with one item returnable for `days`.
async fn order_returnable_for(customer: &Customer, status: &str, days: i64) -> laravel::Result<Order> {
    create_order(
        json!({ "status": status }),
        vec![OrderItemEntry::with(None, json!({ "rma_return_period": days }))],
        Some(customer.clone()),
    )
    .await
}

/// `get(route('shop.customers.account.rma.create'), ['X-Requested-With' => 'XMLHttpRequest'])`:
/// the ids of the orders the grid offers.
async fn returnable_order_ids(app: &Application, customer: &Customer) -> laravel::Result<Vec<u64>> {
    let shopper = Shopper::new(app);

    shopper.login_as_customer(Some(customer.clone())).await?;

    let response = shopper
        .send(
            shopper
                .get(route("shop.customers.account.rma.create"))
                .header("X-Requested-With", "XMLHttpRequest"),
        )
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

    let customer = Customer::factory().create().await?;
    let order = order_returnable_for(&customer, Order::STATUS_COMPLETED, 7).await?;
    let canceled = order_returnable_for(&customer, Order::STATUS_CANCELED, 7).await?;

    app.travel_to(local(2026, 3, 8, 23, 59, 59)?);

    let offered = returnable_order_ids(&app, &customer).await?;
    assert!(
        offered.contains(&u64::from(order.id)),
        "day 7 of 7 is still offered: {offered:?}"
    );
    assert!(
        !offered.contains(&u64::from(canceled.id)),
        "a canceled order is never offered: {offered:?}"
    );

    app.travel_to(local(2026, 3, 9, 0, 0, 0)?);

    let offered = returnable_order_ids(&app, &customer).await?;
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

    let customer = Customer::factory().create().await?;
    let order = order_returnable_for(&customer, Order::STATUS_PROCESSING, 1).await?;

    app.travel_to(local(2026, 3, 3, 23, 59, 59)?);

    let offered = returnable_order_ids(&app, &customer).await?;
    assert!(
        offered.contains(&u64::from(order.id)),
        "one local day later is still offered: {offered:?}"
    );

    app.travel_to(local(2026, 3, 4, 0, 0, 0)?);

    let offered = returnable_order_ids(&app, &customer).await?;
    assert!(
        !offered.contains(&u64::from(order.id)),
        "two local days later is not offered: {offered:?}"
    );
    Ok(())
}

#[laravel::test]
async fn should_stop_offering_a_same_day_return_at_local_midnight_while_utc_is_still_on_that_day(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(local(2026, 3, 1, 10, 0, 0)?);

    let customer = Customer::factory().create().await?;
    let order = order_returnable_for(&customer, Order::STATUS_COMPLETED, 0).await?;

    app.travel_to(local(2026, 3, 1, 23, 59, 59)?);

    let offered = returnable_order_ids(&app, &customer).await?;
    assert!(
        offered.contains(&u64::from(order.id)),
        "the order's own day is offered: {offered:?}"
    );

    let next_midnight = local(2026, 3, 2, 0, 0, 0)?;
    assert_eq!(
        next_midnight.in_tz("UTC")?.date(),
        civil::date(2026, 3, 1),
        "the application timezone is ahead of UTC in this test"
    );

    app.travel_to(next_midnight);

    let offered = returnable_order_ids(&app, &customer).await?;
    assert!(
        !offered.contains(&u64::from(order.id)),
        "the next local day is not offered: {offered:?}"
    );
    Ok(())
}
