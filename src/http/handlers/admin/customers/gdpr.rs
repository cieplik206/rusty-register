//! Port of `Webkul\Admin\Http\Controllers\Customers\GDPRController`.
//!
//! Bagisto's update fires `customer.account.gdpr-request.update.after`, which no listener hears:
//! the admin's `StatusUpdateNotification` listens for `customer.gdpr-request.update.after`. So an
//! update mails no one, here as there.

use laravel::db::{self, col};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::admin::data_grids::customers::gdpr::GDPRDataGrid;
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::gdpr::GDPRDataRequest;
use crate::support::core::repositories::fill;
use crate::support::translator::trans;

/// `GDPRDataRequest::$fillable`.
const FILLABLE: &[&str] = &["customer_id", "email", "status", "type", "message", "revoked_at"];

/// `admin.customers.gdpr.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(GDPRDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.customers.gdpr.index", json!({})).into_response())
}

/// `admin.customers.gdpr.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let request = GDPRDataRequest::find_or_fail(id).await?;

    Ok(Json(json!({ "data": request })))
}

/// `admin.customers.gdpr.update`: the request's fillable columns the input carries.
pub async fn update(Params(id): Params<u32>) -> laravel::Result<Response> {
    GDPRDataRequest::find_or_fail(id).await?;

    let values = fill::fillable(&Value::Object(request_all()), FILLABLE).set("updated_at", laravel::now().timestamp());

    match db::table("gdpr_data_request")
        .filter(col("id").eq(id))
        .update(values)
        .await
    {
        Ok(_) => Ok(Json(json!({
            "message": trans("admin::app.customers.gdpr.index.update-success", &[]),
        }))
        .into_response()),
        Err(error) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "message": trans("admin::app.customers.gdpr.index.update-success-unsent-email", &[]),
                "error": error.to_string(),
            })),
        )
            .into_response()),
    }
}

/// `admin.customers.gdpr.delete`.
pub async fn delete(Params(id): Params<u32>) -> laravel::Result<Response> {
    let request = GDPRDataRequest::find_or_fail(id).await?;

    match db::table("gdpr_data_request")
        .filter(col("id").eq(request.id))
        .delete()
        .await
    {
        Ok(_) => Ok(Json(json!({
            "message": trans("admin::app.customers.gdpr.index.delete-success", &[]),
        }))
        .into_response()),
        Err(_) => Ok((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "message": trans("admin::app.customers.gdpr.index.attribute-reason-error", &[]),
            })),
        )
            .into_response()),
    }
}
