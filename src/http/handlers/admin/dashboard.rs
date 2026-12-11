//! Port of `Webkul\Admin\Http\Controllers\DashboardController`.

use laravel::inertia::Page;
use laravel::prelude::*;
use serde_json::json;

use crate::admin::reporting::dashboard::Dashboard;
use crate::admin::reporting::query;
use crate::support::php;

/// `admin.dashboard.index`.
pub async fn index() -> laravel::Result<Page> {
    let dashboard = Dashboard::new().await?;

    Ok(crate::admin_ui::page(
        "admin.dashboard.index",
        json!({
            "startDate": php::date("Y-m-d", dashboard.start_date()),
            "endDate": php::date("Y-m-d", dashboard.end_date()),
        }),
    ))
}

/// `admin.dashboard.stats`: the stats of the requested `type`.
pub async fn stats() -> laravel::Result<Json<serde_json::Value>> {
    let dashboard = Dashboard::new().await?;

    let kind = query("type").unwrap_or_default();
    let statistics = dashboard.stats(&kind).await?.or_abort(404)?;

    Ok(Json(json!({
        "statistics": statistics,
        "date_range": dashboard.date_range(),
    })))
}
