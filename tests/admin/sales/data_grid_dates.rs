//! Not a port: Bagisto stores dates on the shop's clock, this port stores them in UTC, so the
//! grids show, search, filter and export them on the clock of the application timezone.

use app::models::cart_rule::{CartRule, CartRuleCoupon};
use app::models::sales::Order;
use app::models::user::Admin;
use laravel::db;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use super::{datagrid, params};
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::{admin_session, login_as_admin, route_with};

fn warsaw() -> Application {
    app::testing::configure()
        .with_env("APP_TIMEZONE", "Europe/Warsaw")
        .create()
}

async fn order_placed(at: &str) -> laravel::Result<Order> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;
    let at: Timestamp = at.parse()?;
    db::table("orders")
        .filter(db::col("id").eq(order.id))
        .update(db::values! { created_at: at })
        .await?;
    Ok(order)
}

async fn listing(app: &Application, admin: &Admin, route: &str, query: Value) -> TestResponse {
    datagrid(app.get(route_with(route, params(query))))
        .with_session(admin_session(admin))
        .await
}

/// The orders a date filter finds, in order.
async fn found(app: &Application, admin: &Admin, created_at: Value) -> Vec<String> {
    let response = listing(
        app,
        admin,
        "admin.sales.orders.index",
        json!({
            "filters": { "created_at": created_at },
            "sort": { "column": "created_at", "order": "asc" },
            "pagination": { "per_page": 50, "page": 1 },
        }),
    )
    .await;
    response.assert_ok();
    response.json()["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|order| order["created_at"].as_str().unwrap().to_owned())
        .collect()
}

#[laravel::test(app = warsaw)]
async fn should_show_and_filter_orders_on_the_clock_of_the_shop(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    for at in [
        "2031-01-15T22:59:59Z",
        "2031-01-15T23:00:00Z",
        "2031-01-16T22:59:59Z",
        "2031-01-16T23:00:00Z",
        "2031-07-15T21:59:59Z",
        "2031-07-15T22:00:00Z",
        "2031-07-16T21:59:59Z",
        "2031-07-16T22:00:00Z",
    ] {
        order_placed(at).await?;
    }

    // Winter time is an hour ahead of UTC and summer time two, and an evening order belongs to
    // the next UTC day.
    let winter = ["2031-01-16 00:00:00", "2031-01-16 23:59:59"];
    let summer = ["2031-07-16 00:00:00", "2031-07-16 23:59:59"];
    assert_eq!(found(&app, &admin, json!([["2031-01-16", "2031-01-16"]])).await, winter);
    assert_eq!(found(&app, &admin, json!([["2031-07-16", "2031-07-16"]])).await, summer);
    assert_eq!(found(&app, &admin, json!("2031-07-16")).await, summer);
    assert_eq!(
        found(&app, &admin, json!([["2031-07-17", ""]])).await,
        ["2031-07-17 00:00:00"]
    );
    Ok(())
}

#[laravel::test(app = warsaw)]
async fn should_filter_the_whole_day_the_clock_changes(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    for at in [
        // 30 March 2031 has 23 hours.
        "2031-03-29T22:59:59Z",
        "2031-03-29T23:00:00Z",
        "2031-03-30T21:59:59Z",
        "2031-03-30T22:00:00Z",
        // 26 October 2031 has 25, and its clock shows 02:30 twice.
        "2031-10-25T21:59:59Z",
        "2031-10-25T22:00:00Z",
        "2031-10-26T00:30:00Z",
        "2031-10-26T01:30:00Z",
        "2031-10-26T22:59:59Z",
        "2031-10-26T23:00:00Z",
    ] {
        order_placed(at).await?;
    }

    assert_eq!(
        found(&app, &admin, json!([["2031-03-30", "2031-03-30"]])).await,
        ["2031-03-30 00:00:00", "2031-03-30 23:59:59"]
    );
    assert_eq!(
        found(&app, &admin, json!([["2031-10-26", "2031-10-26"]])).await,
        [
            "2031-10-26 00:00:00",
            "2031-10-26 02:30:00",
            "2031-10-26 02:30:00",
            "2031-10-26 23:59:59"
        ]
    );
    assert_eq!(
        found(&app, &admin, json!([["2031-10-26 02:30:00", "2031-10-26 02:30:00"]])).await,
        ["2031-10-26 02:30:00", "2031-10-26 02:30:00"],
        "both passes of the repeated hour"
    );
    Ok(())
}

#[laravel::test(app = warsaw)]
async fn should_take_the_named_days_from_the_clock_of_the_shop(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    order_placed("2031-07-15T21:30:00Z").await?;
    order_placed("2031-07-15T22:15:00Z").await?;

    // Half past midnight in Warsaw is still the day before in UTC.
    app.travel_to("2031-07-15T22:30:00Z".parse::<Timestamp>()?);
    let admin_again = login_as_admin().await?;

    assert_eq!(found(&app, &admin_again, json!("today")).await, ["2031-07-16 00:15:00"]);
    assert_eq!(found(&app, &admin, json!("yesterday")).await, ["2031-07-15 23:30:00"]);
    Ok(())
}

#[laravel::test(app = warsaw)]
async fn should_export_orders_on_the_clock_of_the_shop(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    order_placed("2031-07-15T22:15:00Z").await?;

    let export = listing(
        &app,
        &admin,
        "admin.sales.orders.index",
        json!({ "export": 1, "format": "csv", "filters": { "created_at": [["2031-07-16", "2031-07-16"]] } }),
    )
    .await;
    export.assert_ok();
    let csv = export.text();
    assert!(csv.contains("2031-07-16 00:15:00"), "{csv}");
    assert!(!csv.contains("22:15:00"), "{csv}");
    Ok(())
}

#[laravel::test(app = warsaw)]
async fn should_leave_the_dates_of_cart_rules_as_they_were_typed(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    let rule = CartRule::factory().create().await?;
    let rule_id = rule.id;
    db::query!(
        "UPDATE cart_rules SET starts_from='2031-07-16 00:00:00',ends_till='2031-07-16 23:59:59' WHERE id={rule_id}"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO cart_rule_coupons(cart_rule_id,code,usage_limit,usage_per_customer,times_used,type,is_primary,expired_at,created_at)
        VALUES({rule_id},'DATED',0,0,0,0,true,'2031-07-16','2031-07-15 22:15:00')"
    )
    .statement()
    .await?;

    let day = json!([["2031-07-16 00:00:00", "2031-07-16 23:59:59"]]);
    let rules = listing(
        &app,
        &admin,
        "admin.marketing.promotions.cart_rules.index",
        json!({ "filters": { "starts_from": day, "ends_till": day } }),
    )
    .await;
    rules
        .assert_ok()
        .assert_json_path("records.0.starts_from", "2031-07-16 00:00:00")
        .assert_json_path("records.0.ends_till", "2031-07-16 23:59:59");

    let coupon = CartRuleCoupon::query()
        .filter(CartRuleCoupon::code.eq("DATED"))
        .first_or_fail()
        .await?;
    let mut coupons_of_the_day = params(json!({ "filters": { "expired_at": day, "created_at": day } }));
    coupons_of_the_day.insert(0, rule_id.into());
    let coupons = datagrid(app.get(route_with(
        "admin.marketing.promotions.cart_rules.coupons.index",
        coupons_of_the_day,
    )))
    .with_session(admin_session(&admin))
    .await;
    coupons
        .assert_ok()
        .assert_json_path("records.0.id", coupon.id)
        .assert_json_path("records.0.expired_at", "2031-07-16")
        .assert_json_path("records.0.created_at", "2031-07-16 00:15:00");
    Ok(())
}

#[laravel::test(app = warsaw)]
async fn should_search_and_filter_bookings_by_the_hours_of_the_shop(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;
    let order = order_placed("2031-07-15T22:15:00Z").await?;
    let from = "2031-07-16T22:30:00Z".parse::<Timestamp>()?.as_second();
    let item = &order.items[0];
    let (order_id, item_id, product_id) = (order.id, item.id, item.product_id);
    let (starts, ends) = (i32::try_from(from)?, i32::try_from(from + 3600)?);
    db::query!(
        "INSERT INTO bookings(order_id,order_item_id,product_id,qty,\"from\",\"to\") VALUES({order_id},{item_id},{product_id},1,{starts},{ends})"
    )
    .statement()
    .await?;

    for filters in [
        json!({ "from": [["2031-07-17 00:00:00", "2031-07-17 00:59:59"]] }),
        json!({ "created_at": [["2031-07-16 00:00:00", "2031-07-16 23:59:59"]] }),
        json!({ "all": ["2031-07-17 00:30"] }),
        json!({ "all": ["2031-07-16 00:15"] }),
    ] {
        let bookings = listing(
            &app,
            &admin,
            "admin.sales.bookings.index",
            json!({ "filters": filters }),
        )
        .await;
        bookings
            .assert_ok()
            .assert_json_path("meta.total", 1)
            .assert_json_path("records.0.created_at", "2031-07-16 00:15:00");
    }
    Ok(())
}
