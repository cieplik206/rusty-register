//! Port of `Webkul\Admin\Http\Controllers\NotificationController` and the
//! `Webkul\Notification\Repositories\NotificationRepository` queries it runs.

use laravel::db::{self, Builder, Values, col};
use laravel::inertia::Page;
use laravel::pagination::{self, Paginator};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};
use serde_json::{Map, Value, json};

use crate::admin::reporting::rows;
use crate::http::auth::admin as auth;
use crate::support::core::config::display;
use crate::support::{core, routes, translator};

/// `readsOrderNotifications()`: order notifications are for admins who may view orders.
async fn reads_order_notifications(session: &Session) -> laravel::Result<bool> {
    let admin = auth::user(session).await?;

    Ok(auth::has_permission(admin.as_ref(), "sales.orders"))
}

/// `admin.notification.index`.
pub async fn index(session: Session) -> laravel::Result<Page> {
    laravel::abort_if(!reads_order_notifications(&session).await?, 401)?;

    Ok(crate::admin_ui::page("admin.notifications.index", ()))
}

/// `admin.notification.get_notification`: a page of the notifications, filtered by the request's
/// `status`, `read` and `limit`, with how many orders each status holds.
pub async fn get_notifications(session: Session) -> laravel::Result<Json<Value>> {
    if !reads_order_notifications(&session).await? {
        return Ok(Json(json!({
            "search_results": [],
            "status_count": "",
            "total_unread": 0,
        })));
    }

    let mut params = core::current().request().input.clone();
    params.remove("page");

    let search_results = if params.is_empty() {
        get_all(&params).await?
    } else {
        get_params_data(&params).await?
    };

    Ok(Json(json!({
        "search_results": search_results["notifications"],
        "status_count": search_results["status_counts"],
        "total_unread": total_unread().await?,
    })))
}

/// `admin.notification.viewed_notification`: the order's notification is read, and the admin is
/// taken to the order.
pub async fn viewed_notifications(session: Session, Params(order_id): Params<u32>) -> laravel::Result<Redirect> {
    laravel::abort_if(!reads_order_notifications(&session).await?, 401)?;

    let notification = db::table("notifications")
        .filter(col("order_id").eq(order_id))
        .value::<u32>("id")
        .await?
        .or_abort(404)?;

    db::table("notifications")
        .filter(col("id").eq(notification))
        .update(Values::new().set("read", true).set("updated_at", laravel::now()))
        .await?;

    Ok(Redirect::to(routes::url(
        "admin.sales.orders.view",
        vec![order_id.into()],
    )?))
}

/// `admin.notification.read_all`: every unread notification is read.
pub async fn read_all_notifications(session: Session) -> laravel::Result<Json<Value>> {
    laravel::abort_if(!reads_order_notifications(&session).await?, 401)?;

    db::table("notifications")
        .filter(col("read").eq(false))
        .update(Values::new().set("read", true).set("updated_at", laravel::now()))
        .await?;

    let mut params = Map::new();
    params.insert("limit".to_owned(), json!(5));
    params.insert("read".to_owned(), json!(0));

    Ok(Json(json!({
        "search_results": get_params_data(&params).await?,
        "total_unread": total_unread().await?,
        "success_message": translator::trans("admin::app.notifications.marked-success", &[]),
    })))
}

/// `$this->notificationRepository->where('read', 0)->count()`.
async fn total_unread() -> laravel::Result<u64> {
    db::table("notifications").filter(col("read").eq(false)).count().await
}

/// `NotificationRepository::getParamsData($params)`.
async fn get_params_data(params: &Map<String, Value>) -> laravel::Result<Value> {
    let mut query = db::table("notifications");

    if let Some(status) = params.get("status").map(display).filter(|status| status != "All") {
        query =
            query.filter(col("order_id").is_in(db::table("orders").select(["id"]).filter(col("status").eq(status))));
    }

    if let Some(read) = params.get("read").filter(|_| params.contains_key("limit")) {
        query = query.filter(col("read").eq(display(read) == "1" || read == &json!(true)));
    }

    let per_page = params
        .get("limit")
        .map(display)
        .and_then(|limit| limit.parse::<u64>().ok())
        .unwrap_or(10);

    Ok(json!({
        "notifications": paginate(query, per_page).await?,
        "status_counts": status_counts().await?,
    }))
}

/// `NotificationRepository::getAll($params)`.
async fn get_all(params: &Map<String, Value>) -> laravel::Result<Value> {
    let per_page = params
        .get("limit")
        .map(display)
        .and_then(|limit| limit.parse::<u64>().ok())
        .unwrap_or(10);

    Ok(json!({
        "notifications": paginate(db::table("notifications"), per_page).await?,
        "status_counts": status_counts().await?,
    }))
}

/// The orders' statuses with how many notified orders hold each.
async fn status_counts() -> laravel::Result<Value> {
    let counts = rows(
        db::table("notifications")
            .join("orders", col("notifications.order_id").eq(col("orders.id")))
            .select([
                col("orders.status").alias("status"),
                db::raw!("COUNT(*)").alias("status_count"),
            ])
            .group_by(["orders.status"]),
    )
    .await?;

    Ok(Value::Array(counts.into_iter().map(Value::Object).collect()))
}

/// `$query->with('order')->latest()->paginate($perPage)`.
async fn paginate(query: Builder, per_page: u64) -> laravel::Result<Paginator<Value>> {
    let page = pagination::current_page();
    let total = query.count().await?;

    let notifications = rows(
        query
            .order_by(col("created_at").desc())
            .limit(per_page)
            .offset(page.saturating_sub(1) * per_page),
    )
    .await?;

    let mut items = Vec::new();
    for mut notification in notifications {
        let read = notification
            .get("read")
            .map(display)
            .is_some_and(|read| read == "1" || read == "true");
        notification.insert("read".to_owned(), json!(read));

        let order_id = notification.get("order_id").cloned().unwrap_or(Value::Null);
        let order = rows(db::table("orders").filter(col("id").eq(display(&order_id))))
            .await?
            .into_iter()
            .next()
            .map(|mut order| {
                let datetime = order.get("created_at").and_then(for_humans);
                order.insert("datetime".to_owned(), json!(datetime));
                Value::Object(order)
            })
            .unwrap_or(Value::Null);

        notification.insert("order".to_owned(), order);
        items.push(Value::Object(notification));
    }

    Ok(Paginator::new(items, total, per_page, page))
}

/// `$this->created_at?->diffForHumans()`, of a stored UTC time.
fn for_humans(value: &Value) -> Option<String> {
    let text = display(value);
    let datetime = civil::DateTime::strptime("%Y-%m-%d %H:%M:%S", &text).ok()?;
    let timestamp: Timestamp = datetime.in_tz("UTC").ok()?.timestamp();

    Some(timestamp.for_humans())
}
