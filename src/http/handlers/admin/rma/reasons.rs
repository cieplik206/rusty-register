//! Port of `Webkul\Admin\Http\Controllers\Sales\RMA\ReasonController`.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{failure, flag, input, integer, mass_delete_message, mass_destroy_indices, mass_update_indices, message};
use crate::admin::data_grids::rma::reasons::ReasonDataGrid;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::validate;
use crate::models::rma::{RMAReason, RMAReasonResolution};
use crate::rma::events::{
    RmaReasonCreated, RmaReasonCreating, RmaReasonDeleted, RmaReasonDeleting, RmaReasonUpdated, RmaReasonUpdating,
};
use crate::support::core::config::display;

const RULES: [(&str, &str); 4] = [
    ("title", "required|max:255"),
    ("status", "required|boolean"),
    ("position", "required"),
    ("resolution_type", "required|array|min:1"),
];

/// `request()->resolution_type`.
fn resolution_types(input: &Value) -> Vec<String> {
    match &input["resolution_type"] {
        Value::Array(types) => types.iter().map(display).collect(),
        Value::Object(types) => types.values().map(display).collect(),
        _ => Vec::new(),
    }
}

/// `admin.sales.rma.reasons.index`: the page, or its grid for the page's requests.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(ReasonDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.rma.reasons.index", ()).into_response())
}

/// `admin.sales.rma.reasons.store`: the reason and the resolutions it is offered for.
pub async fn store() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &RULES).await?;

    RmaReasonCreating.dispatch().await?;

    let reason = create!(RMAReason {
        title: display(&input["title"]),
        status: flag(&input["status"]),
        position: integer(&input["position"]).unwrap_or_default(),
    })
    .await?;

    for resolution_type in resolution_types(&input) {
        create!(RMAReasonResolution {
            rma_reason_id: reason.id,
            resolution_type: resolution_type,
        })
        .await?;
    }

    RmaReasonCreated { reason }.dispatch().await?;

    Ok(message("admin::app.sales.rma.reasons.create.success"))
}

/// `admin.sales.rma.reasons.edit`: the reason, its `reasonResolutions` as the resolution types it
/// is offered for, and the loaded `reason_resolutions` rows.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let reason = RMAReason::find_or_fail(id).await?;

    let resolutions = RMAReasonResolution::query()
        .filter(RMAReasonResolution::rma_reason_id.eq(reason.id))
        .get()
        .await?;

    let mut data = serde_json::to_value(&reason)?;
    data["reasonResolutions"] = json!(
        resolutions
            .iter()
            .map(|resolution| resolution.resolution_type.clone())
            .collect::<Vec<_>>()
    );
    data["reason_resolutions"] = serde_json::to_value(&resolutions)?;

    Ok(Json(data))
}

/// `$this->rmaReasonRepository->update(request()->only('title', 'status', 'position'), $id)`.
async fn update_reason(input: &Value, id: u32) -> laravel::Result<RMAReason> {
    let mut reason = RMAReason::find_or_fail(id).await?;
    let mut update = reason.update();

    if input.get("title").is_some() {
        update = update.title(display(&input["title"]));
    }

    if input.get("status").is_some() {
        update = update.status(flag(&input["status"]));
    }

    if input.get("position").is_some() {
        update = update.position(integer(&input["position"]).unwrap_or_default());
    }

    update.await?;

    Ok(reason)
}

/// `admin.sales.rma.reasons.update`: the reason, offered for exactly the resolution types given.
pub async fn update(Params(id): Params<u32>) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &RULES).await?;

    RmaReasonUpdating { id }.dispatch().await?;

    let reason = update_reason(&input, id).await?;

    let resolution_types = resolution_types(&input);

    RMAReasonResolution::query()
        .filter(RMAReasonResolution::rma_reason_id.eq(reason.id))
        .filter(RMAReasonResolution::resolution_type.is_not_in(resolution_types.clone()))
        .delete()
        .await?;

    for resolution_type in resolution_types {
        let exists = RMAReasonResolution::query()
            .filter(RMAReasonResolution::rma_reason_id.eq(reason.id))
            .filter(RMAReasonResolution::resolution_type.eq(resolution_type.clone()))
            .exists()
            .await?;

        if !exists {
            create!(RMAReasonResolution {
                rma_reason_id: reason.id,
                resolution_type: resolution_type,
            })
            .await?;
        }
    }

    RmaReasonUpdated { reason }.dispatch().await?;

    Ok(message("admin::app.sales.rma.reasons.edit.success"))
}

/// `$this->rmaReasonRepository->delete($id)`.
async fn delete_reason(id: u32) -> laravel::Result<()> {
    RmaReasonDeleting { id }.dispatch().await?;

    RMAReason::find_or_fail(id).await?.delete().await?;

    RmaReasonDeleted { id }.dispatch().await
}

/// `admin.sales.rma.reasons.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Ok(match delete_reason(id).await {
        Ok(()) => message("admin::app.sales.rma.reasons.index.datagrid.delete-success"),
        Err(_) => failure("admin::app.sales.rma.reasons.index.datagrid.reason-error"),
    })
}

/// `admin.sales.rma.reasons.mass_update`.
pub async fn mass_update() -> laravel::Result<Response> {
    let input = input();
    let ids = mass_update_indices(&input).await?;

    for id in ids {
        RmaReasonUpdating { id }.dispatch().await?;

        let reason = update_reason(&json!({ "status": input["value"] }), id).await?;

        RmaReasonUpdated { reason }.dispatch().await?;
    }

    Ok(message("admin::app.sales.rma.reasons.edit.mass-update-success"))
}

/// `admin.sales.rma.reasons.mass_delete`: deletes the requested reasons that still exist, and
/// says how many were already gone.
pub async fn mass_destroy() -> laravel::Result<Response> {
    let input = input();
    let requested = mass_destroy_indices(&input).await?;

    let existing: Vec<u32> = RMAReason::query()
        .filter(RMAReason::id.is_in(requested.clone()))
        .pluck(RMAReason::id)
        .await?;

    for id in &existing {
        if delete_reason(*id).await.is_err() {
            return Ok(failure("admin::app.sales.rma.reasons.index.datagrid.reason-error"));
        }
    }

    Ok(mass_delete_message(
        requested.len(),
        existing.len(),
        "admin::app.sales.rma.reasons.index.datagrid.mass-delete-partial",
        "admin::app.sales.rma.reasons.index.datagrid.mass-delete-success",
    ))
}
