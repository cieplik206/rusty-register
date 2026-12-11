//! Port of `packages/Webkul/Admin/tests/Feature/Sales/BookingTest.php`.

use app::support::php;
use app::support::translator::trans;
use laravel::db::{self, Values};
use laravel::testing::prelude::*;
use laravel::time::{ToSpan, civil};
use serde_json::json;

use super::{get_json, params};
use crate::support::{admin_session, assert_see_text, login_as_admin, route, route_with};

// Index

#[laravel::test]
async fn should_return_the_bookings_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.bookings.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.booking.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_bookings_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.bookings.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Calendar View

#[laravel::test]
async fn should_return_bookings_data_for_calendar_view(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.get(route_with(
        "admin.sales.bookings.get",
        params(json!({ "view_type": "week" })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_structure(json!(["bookings"]));
    Ok(())
}

#[laravel::test]
async fn should_return_the_bookings_of_a_later_week_the_calendar_asks_for_by_its_en_us_dates(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let first_day = php::now().date().checked_add(14.days())?;
    let last_day = first_day.checked_add(6.days())?;
    let from = first_day
        .at(10, 0, 0, 0)
        .in_tz(&php::timezone())?
        .timestamp()
        .as_second();

    db::table("bookings")
        .insert(vec![
            Values::new().set("qty", 1).set("from", from).set("to", from + 2700),
        ])
        .await?;

    // `new Date(startDate).toLocaleDateString("en-US")`.
    let en_us = |date: civil::Date| date.strftime("%-m/%-d/%Y").to_string();

    let response = get_json(app.get(route_with(
        "admin.sales.bookings.get",
        params(json!({ "view_type": "week", "startDate": en_us(first_day), "endDate": en_us(last_day) })),
    )))
    .with_session(admin_session(&admin))
    .await;

    response.assert_ok();
    assert_eq!(response.json()["bookings"].as_array().map(Vec::len), Some(1));
    Ok(())
}
