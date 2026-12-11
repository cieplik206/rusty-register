//! Port of `Webkul\Admin\Http\Controllers\Sales\RMA\RulesController`.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    failure, flag, input, integer, mass_delete_message, mass_destroy_indices, mass_update_indices, message, text,
};
use crate::admin::data_grids::rma::rules::RulesDataGrid;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::validate;
use crate::models::rma::RMARule;
use crate::rma::events::{
    RmaRuleCreated, RmaRuleCreating, RmaRuleDeleted, RmaRuleDeleting, RmaRuleUpdated, RmaRuleUpdating,
};

const RULES: [(&str, &str); 3] = [
    ("name", "required|max:255"),
    ("status", "required|boolean"),
    ("description", "required|max:255"),
];

/// `admin.sales.rma.rules.index`: the page, or its grid for the page's requests.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(RulesDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.rma.rules.index", ()).into_response())
}

/// `admin.sales.rma.rules.store`.
pub async fn store() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &RULES).await?;

    RmaRuleCreating.dispatch().await?;

    let rule = create!(RMARule {
        name: text(&input["name"]),
        status: flag(&input["status"]),
        description: text(&input["description"]),
        return_period: integer(&input["return_period"]),
    })
    .await?;

    RmaRuleCreated { rule }.dispatch().await?;

    Ok(message("admin::app.sales.rma.rules.create.success"))
}

/// `admin.sales.rma.rules.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<RMARule>> {
    Ok(Json(RMARule::find_or_fail(id).await?))
}

/// `$this->rmaRulesRepository->update(request()->only('name', 'status', 'description',
/// 'return_period'), $id)`.
async fn update_rule(input: &Value, id: u32) -> laravel::Result<RMARule> {
    let mut rule = RMARule::find_or_fail(id).await?;
    let mut update = rule.update();

    if input.get("name").is_some() {
        update = update.name(text(&input["name"]));
    }

    if input.get("status").is_some() {
        update = update.status(flag(&input["status"]));
    }

    if input.get("description").is_some() {
        update = update.description(text(&input["description"]));
    }

    if input.get("return_period").is_some() {
        update = update.return_period(integer(&input["return_period"]));
    }

    update.await?;

    Ok(rule)
}

/// `admin.sales.rma.rules.update`.
pub async fn update(Params(id): Params<u32>) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &RULES).await?;

    RmaRuleUpdating { id }.dispatch().await?;

    let rule = update_rule(&input, id).await?;

    RmaRuleUpdated { rule }.dispatch().await?;

    Ok(message("admin::app.sales.rma.rules.edit.success"))
}

/// `$this->rmaRulesRepository->delete($id)`.
async fn delete_rule(id: u32) -> laravel::Result<()> {
    RmaRuleDeleting { id }.dispatch().await?;

    RMARule::find_or_fail(id).await?.delete().await?;

    RmaRuleDeleted { id }.dispatch().await
}

/// `admin.sales.rma.rules.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Ok(match delete_rule(id).await {
        Ok(()) => message("admin::app.sales.rma.rules.index.datagrid.delete-success"),
        Err(_) => failure("admin::app.sales.rma.rules.index.datagrid.reason-error"),
    })
}

/// `admin.sales.rma.rules.mass_update`.
pub async fn mass_update() -> laravel::Result<Response> {
    let input = input();
    let ids = mass_update_indices(&input).await?;

    for id in ids {
        RmaRuleUpdating { id }.dispatch().await?;

        let rule = update_rule(&json!({ "status": input["value"] }), id).await?;

        RmaRuleUpdated { rule }.dispatch().await?;
    }

    Ok(message("admin::app.sales.rma.rules.edit.mass-update-success"))
}

/// `admin.sales.rma.rules.mass_delete`: deletes the requested rules that still exist, and says
/// how many were already gone.
pub async fn mass_destroy() -> laravel::Result<Response> {
    let input = input();
    let requested = mass_destroy_indices(&input).await?;

    let existing: Vec<u32> = RMARule::query()
        .filter(RMARule::id.is_in(requested.clone()))
        .pluck(RMARule::id)
        .await?;

    for id in &existing {
        if delete_rule(*id).await.is_err() {
            return Ok(failure("admin::app.sales.rma.rules.index.datagrid.reason-error"));
        }
    }

    Ok(mass_delete_message(
        requested.len(),
        existing.len(),
        "admin::app.sales.rma.rules.index.datagrid.mass-delete-partial",
        "admin::app.sales.rma.rules.index.datagrid.mass-delete-success",
    ))
}
