//! Port of `packages/Webkul/Admin/tests/Feature/NotificationScopeTest.php`.

use app::models::notification::Notification;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::{admin_session, login_as_admin, login_as_admin_with_permissions, route, route_with};

/// `notifyOfOrder()`: record the only order notification there is, as placing an order does.
async fn notify_of_order() -> laravel::Result<Notification> {
    Notification::query().delete().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    create!(Notification {
        r#type: "order",
        order_id: order.id,
        read: false,
    })
    .await
}

/// PHP's `empty()`, which Pest's `toBeEmpty` asserts.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(flag) => !flag,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty() || text == "0",
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
    }
}

/// `count($value)`, as Pest's `toHaveCount` asserts.
fn count(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.len(),
        Value::Object(fields) => fields.len(),
        _ => panic!("expected an array to count, got {value}"),
    }
}

// The Notification Feed

#[laravel::test]
async fn should_not_hand_order_notifications_to_an_admin_who_may_not_view_orders(
    app: Application,
) -> laravel::Result<()> {
    notify_of_order().await?;

    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    let response = app
        .get(route("admin.notification.get_notification"))
        .header("accept", "application/json")
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let json = response.json();
    assert!(is_empty(&json["search_results"]["data"]));
    assert_eq!(json["total_unread"], json!(0));
    assert!(is_empty(&json["status_count"]));
    Ok(())
}

#[laravel::test]
async fn should_hand_order_notifications_to_an_admin_who_may_view_orders(app: Application) -> laravel::Result<()> {
    notify_of_order().await?;

    let admin = login_as_admin_with_permissions(&["dashboard", "sales", "sales.orders"]).await?;

    let response = app
        .get(route("admin.notification.get_notification"))
        .header("accept", "application/json")
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let json = response.json();
    assert_eq!(count(&json["search_results"]["data"]), 1);
    assert_eq!(json["total_unread"], json!(1));
    Ok(())
}

#[laravel::test]
async fn should_hand_order_notifications_to_an_admin_whose_role_grants_everything(
    app: Application,
) -> laravel::Result<()> {
    notify_of_order().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.notification.get_notification"))
        .header("accept", "application/json")
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let json = response.json();
    assert_eq!(count(&json["search_results"]["data"]), 1);
    assert_eq!(json["total_unread"], json!(1));
    Ok(())
}

// The Notification Screen And Its Actions

#[laravel::test]
async fn should_refuse_the_notification_screen_to_an_admin_who_may_not_view_orders(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.notification.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_mark_notifications_read_for_an_admin_who_may_not_view_orders(
    app: Application,
) -> laravel::Result<()> {
    notify_of_order().await?;

    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.post(route("admin.notification.read_all"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();

    assert_eq!(
        Notification::query()
            .filter(Notification::read.eq(false))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_open_an_order_through_a_notification_for_an_admin_who_may_not_view_orders(
    app: Application,
) -> laravel::Result<()> {
    let mut notification = notify_of_order().await?;

    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route_with(
        "admin.notification.viewed_notification",
        vec![notification.order_id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_unauthorized();

    notification.refresh().await?;
    assert!(!notification.read);
    Ok(())
}

// The Header Bell

#[laravel::test]
async fn should_leave_the_notification_bell_out_of_the_header_for_an_admin_who_may_not_view_orders(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.dashboard.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_dont_see_html("<v-notifications");
    Ok(())
}
