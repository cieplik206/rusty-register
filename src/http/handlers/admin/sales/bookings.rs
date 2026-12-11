//! Port of `Webkul\Admin\Http\Controllers\Sales\BookingController` and of
//! `BookingRepository::getBookings`.

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::{ToSpan, ZonedDateTime, civil};
use serde_json::{Value, json};

use crate::admin::data_grids::sales::bookings::{BookingDataGrid, unix_date};
use crate::data_grid::GridRow;
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::admin::settings::datagrid;
use crate::support::core::config::display;
use crate::support::{core, php};

/// `admin.sales.bookings.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(BookingDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.bookings.index", json!({})).into_response())
}

/// `Carbon::createFromTimeString("$date $time")` in the application timezone.
fn at(date: &str, time: &str) -> Option<ZonedDateTime> {
    let datetime = format!("{} {time}", date.trim());

    // The calendar sends `toLocaleDateString("en-US")`, which PHP's parser reads as `m/d/Y`.
    ["%Y-%m-%d %H:%M:%S", "%m/%d/%Y %H:%M:%S"]
        .into_iter()
        .find_map(|format| civil::DateTime::strptime(format, &datetime).ok())?
        .in_tz(&php::timezone())
        .ok()
}

/// `Carbon::now()->startOfWeek()` and `->endOfWeek()`: Monday's start and Sunday's end.
fn this_week() -> Option<(ZonedDateTime, ZonedDateTime)> {
    let now = php::now();
    let monday = now
        .date()
        .checked_sub(i64::from(now.weekday().to_monday_zero_offset()).days())
        .ok()?;
    let sunday = monday.checked_add(6.days()).ok()?;

    Some((
        monday.at(0, 0, 0, 0).in_tz(&php::timezone()).ok()?,
        sunday.at(23, 59, 59, 0).in_tz(&php::timezone()).ok()?,
    ))
}

/// `admin.sales.bookings.get`: the grid, or for a calendar `view_type` the bookings that overlap
/// the requested dates, this week by default.
pub async fn get() -> laravel::Result<Response> {
    let input = request_all();

    if input
        .get("view_type")
        .is_none_or(|view_type| display(view_type).is_empty())
    {
        return datagrid(BookingDataGrid::data_grid()).await;
    }

    let week = this_week();
    let requested = |key: &str, time: &str| {
        input
            .get(key)
            .map(display)
            .filter(|date| !date.is_empty())
            .and_then(|date| at(&date, time))
    };

    let start = requested("startDate", "00:00:01").or_else(|| week.as_ref().map(|week| week.0.clone()));
    let end = requested("endDate", "23:59:59").or_else(|| week.as_ref().map(|week| week.1.clone()));

    let (Some(start), Some(end)) = (start, end) else {
        return Ok(Json(json!({ "bookings": [] })).into_response());
    };

    let core = core::current();
    let locale = core
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_default();
    let channel = core.current_channel_code().unwrap_or_default().to_owned();

    let rows = db::table("bookings")
        .select([
            "bookings.id",
            "bookings.order_id",
            "bookings.from as start",
            "bookings.to as end",
            "orders.status as status",
            "orders.customer_email as email",
            "orders.created_at as created_at",
            "products.sku as product_sku",
            "product_flat.name as product_name",
            "order_items.additional as item_additional",
            "addresses.address as address",
            "addresses.phone as contact",
            "addresses.city as city",
            "addresses.state as state",
            "addresses.country as country",
            "addresses.postcode as postcode",
        ])
        .add_select([db::raw!(
            "CONCAT(orders.customer_first_name, ' ', orders.customer_last_name) as full_name"
        )])
        .left_join("orders", col("bookings.order_id").eq(col("orders.id")))
        .left_join("order_items", col("bookings.order_item_id").eq(col("order_items.id")))
        .left_join("products", col("bookings.product_id").eq(col("products.id")))
        .left_join(
            "product_flat",
            col("product_flat.product_id").eq(col("products.id"))
                & col("product_flat.locale").eq(locale)
                & col("product_flat.channel").eq(channel),
        )
        .left_join("addresses", col("bookings.order_id").eq(col("addresses.order_id")))
        .filter(col("bookings.from").le(end.timestamp().as_second()))
        .filter(col("bookings.to").ge(start.timestamp().as_second()))
        .distinct()
        .get::<GridRow>()
        .await?;

    let bookings: Vec<Value> = rows
        .into_iter()
        .map(|GridRow(mut booking)| {
            booking.insert("start".to_owned(), unix_date(&booking["start"], "Y-m-d h:i A"));
            booking.insert("end".to_owned(), unix_date(&booking["end"], "Y-m-d h:i A"));

            let additional = match booking.remove("item_additional") {
                Some(Value::String(text)) => serde_json::from_str(&text).unwrap_or(Value::Null),
                Some(additional) => additional,
                None => Value::Null,
            };
            booking.insert(
                "attributes".to_owned(),
                additional.get("attributes").cloned().unwrap_or_else(|| json!([])),
            );

            Value::Object(booking)
        })
        .collect();

    Ok(Json(json!({ "bookings": bookings })).into_response())
}
