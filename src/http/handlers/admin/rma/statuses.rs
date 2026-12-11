//! Port of `Webkul\Admin\Http\Controllers\Sales\RMA\StatusController`.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{failure, flag, input, mass_destroy_indices, mass_update_indices, message, text};
use crate::admin::data_grids::rma::statuses::StatusDataGrid;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::validate;
use crate::models::rma::RMAStatus;
use crate::rma::events::{
    RmaStatusCreated, RmaStatusCreating, RmaStatusDeleted, RmaStatusDeleting, RmaStatusUpdated, RmaStatusUpdating,
};

/// `admin.sales.rma.statuses.index`: the page, or its grid for the page's requests.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(StatusDataGrid::data_grid().await?).await;
    }

    Ok(crate::admin_ui::page("admin.sales.rma.statuses.index", ()).into_response())
}

/// `admin.sales.rma.statuses.store`.
pub async fn store() -> laravel::Result<Response> {
    let input = input();

    validate(
        &input,
        &[
            ("title", "required|max:255|unique:rma_statuses,title"),
            ("status", "required|boolean"),
        ],
    )
    .await?;

    RmaStatusCreating.dispatch().await?;

    let status = create!(RMAStatus {
        title: text(&input["title"]),
        status: flag(&input["status"]),
        color: text(&input["color"]),
    })
    .await?;

    RmaStatusCreated { status }.dispatch().await?;

    Ok(message("admin::app.sales.rma.rma-status.create.success"))
}

/// `admin.sales.rma.statuses.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<RMAStatus>> {
    Ok(Json(RMAStatus::find_or_fail(id).await?))
}

/// `$this->rmaStatusRepository->update(request()->only('title', 'status', 'color'), $id)`.
async fn update_status(input: &Value, id: u32) -> laravel::Result<RMAStatus> {
    let mut status = RMAStatus::find_or_fail(id).await?;
    let mut update = status.update();

    if input.get("title").is_some() {
        update = update.title(text(&input["title"]));
    }

    if input.get("status").is_some() {
        update = update.status(flag(&input["status"]));
    }

    if input.get("color").is_some() {
        update = update.color(text(&input["color"]));
    }

    update.await?;

    Ok(status)
}

/// `admin.sales.rma.statuses.update`.
pub async fn update(Params(id): Params<u32>) -> laravel::Result<Response> {
    let input = input();

    let unique = format!("required|max:255|unique:rma_statuses,title,{id}");
    validate(&input, &[("title", unique.as_str()), ("status", "required|boolean")]).await?;

    RmaStatusUpdating { id }.dispatch().await?;

    let status = update_status(&input, id).await?;

    RmaStatusUpdated { status }.dispatch().await?;

    Ok(message("admin::app.sales.rma.rma-status.edit.success"))
}

/// `$this->rmaStatusRepository->where('default', 0)->delete($id)`: the repository forwards
/// `where` to an Eloquent builder, whose `delete()` takes no id, so every status that is not one
/// of the defaults goes.
async fn delete_non_default() -> laravel::Result<u64> {
    RMAStatus::query().filter(RMAStatus::default.eq(Some(0))).delete().await
}

/// `admin.sales.rma.statuses.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let deleted = async {
        RmaStatusDeleting { id }.dispatch().await?;

        delete_non_default().await?;

        RmaStatusDeleted { id }.dispatch().await
    }
    .await;

    Ok(match deleted {
        Ok(()) => message("admin::app.sales.rma.rma-status.index.datagrid.delete-success"),
        Err(_) => failure("admin::app.sales.rma.rma-status.index.datagrid.reason-error"),
    })
}

/// `admin.sales.rma.statuses.mass_update`.
pub async fn mass_update() -> laravel::Result<Response> {
    let input = input();
    let ids = mass_update_indices(&input).await?;

    for id in ids {
        RmaStatusUpdating { id }.dispatch().await?;

        let status = update_status(&json!({ "status": input["value"] }), id).await?;

        RmaStatusUpdated { status }.dispatch().await?;
    }

    Ok(message("admin::app.sales.rma.rma-status.edit.mass-update-success"))
}

/// `admin.sales.rma.statuses.mass_delete`.
pub async fn mass_destroy() -> laravel::Result<Response> {
    let input = input();
    let ids = mass_destroy_indices(&input).await?;

    let deleted = async {
        for id in ids {
            RmaStatusDeleting { id }.dispatch().await?;

            delete_non_default().await?;

            RmaStatusDeleted { id }.dispatch().await?;
        }

        Ok::<(), laravel::Error>(())
    }
    .await;

    Ok(match deleted {
        Ok(()) => message("admin::app.sales.rma.rma-status.index.datagrid.mass-delete-success"),
        Err(_) => failure("admin::app.sales.rma.rma-status.index.datagrid.reason-error"),
    })
}
