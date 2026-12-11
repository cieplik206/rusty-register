//! Port of `Webkul\Admin\Http\Controllers\Sales\RMA\CustomFieldController`.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{failure, flag, input, integer, mass_delete_message, mass_destroy_indices, message, text};
use crate::admin::data_grids::rma::custom_fields::CustomFieldDataGrid;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::validate;
use crate::models::rma::{RMACustomField, RMACustomFieldOption};
use crate::rma::events::{
    RmaCustomFieldCreated, RmaCustomFieldCreating, RmaCustomFieldDeleted, RmaCustomFieldDeleting,
    RmaCustomFieldUpdated, RmaCustomFieldUpdating,
};
use crate::support::core::config::{display, is_truthy};
use crate::support::routes;
use crate::support::translator::trans;

/// The field types that carry options.
const OPTION_TYPES: [&str; 4] = ["select", "multiselect", "checkbox", "radio"];

/// The rules `store` and `update` share, with the `code` rule given.
fn rules(code: &str) -> [(&str, &str); 6] {
    [
        ("label", "required|max:255"),
        ("code", code),
        ("position", "required"),
        (
            "type",
            "required|in:text,textarea,select,multiselect,checkbox,radio,date",
        ),
        (
            "options",
            "required_if:type,select,multiselect,checkbox,radio|array|min:1",
        ),
        (
            "value",
            "required_if:type,select,multiselect,checkbox,radio|array|min:1",
        ),
    ]
}

/// The fields `request()->only('label', 'code', 'position', 'type', 'is_required',
/// 'input_validation', 'status')` gives, as the builder sets them.
macro_rules! fill_fields {
    ($builder:expr, $input:expr) => {{
        let input: &Value = $input;
        let mut builder = $builder;

        if input.get("label").is_some() {
            builder = builder.label(text(&input["label"]));
        }
        if input.get("code").is_some() {
            builder = builder.code(display(&input["code"]));
        }
        if input.get("position").is_some() {
            builder = builder.position(integer(&input["position"]));
        }
        if input.get("type").is_some() {
            builder = builder.r#type(text(&input["type"]));
        }
        if input.get("is_required").is_some() {
            builder = builder.is_required(flag(&input["is_required"]));
        }
        if input.get("input_validation").is_some() {
            builder = builder.input_validation(text(&input["input_validation"]));
        }
        if input.get("status").is_some() {
            builder = builder.status(flag(&input["status"]));
        }

        builder
    }};
}

/// `RMACustomFieldOptionRepository::createOption`: an option per entry of `options`, valued by the
/// entry of `value` at the same key.
async fn create_options(input: &Value, custom_field_id: u32) -> laravel::Result<()> {
    if !OPTION_TYPES.contains(&display(&input["type"]).as_str()) || !is_truthy(&input["options"]) {
        return Ok(());
    }

    let entries: Vec<(String, Value)> = match &input["options"] {
        Value::Array(options) => options
            .iter()
            .enumerate()
            .map(|(key, option)| (key.to_string(), option.clone()))
            .collect(),
        Value::Object(options) => options
            .iter()
            .map(|(key, option)| (key.clone(), option.clone()))
            .collect(),
        _ => Vec::new(),
    };

    for (key, option) in entries {
        let value = match &input["value"] {
            Value::Array(values) => key.parse::<usize>().ok().and_then(|key| values.get(key)),
            Value::Object(values) => values.get(&key),
            _ => None,
        }
        .cloned()
        .unwrap_or(Value::Null);

        create!(RMACustomFieldOption {
            rma_custom_field_id: custom_field_id,
            name: text(&option),
            value: text(&value),
        })
        .await?;
    }

    Ok(())
}

/// `admin.sales.rma.custom_fields.index`: the page, or its grid for the page's requests.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CustomFieldDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.rma.custom-fields.index", ()).into_response())
}

/// `admin.sales.rma.custom_fields.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.sales.rma.custom-fields.create", ()).into_response())
}

/// `admin.sales.rma.custom_fields.store`: the field and its options.
pub async fn store(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &rules("required|max:255|unique:rma_custom_fields,code")).await?;

    RmaCustomFieldCreating.dispatch().await?;

    let custom_field = fill_fields!(RMACustomField::create(), &input).await?;

    create_options(&input, custom_field.id).await?;

    RmaCustomFieldCreated { custom_field }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.sales.rma.custom-field.create.success", &[]),
    );

    Ok(routes::redirect("admin.sales.rma.custom_fields.index")?.into_response())
}

/// `admin.sales.rma.custom_fields.edit`: the form, with the field and its options.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let rma_data = match RMACustomField::find(id).await? {
        Some(custom_field) => {
            let options = RMACustomFieldOption::query()
                .filter(RMACustomFieldOption::rma_custom_field_id.eq(custom_field.id))
                .get()
                .await?;

            let mut data = serde_json::to_value(&custom_field)?;
            data["options"] = serde_json::to_value(options)?;
            data
        }
        None => Value::Null,
    };

    Ok(crate::admin_ui::page("admin.sales.rma.custom-fields.edit", json!({ "rmaData": rma_data })).into_response())
}

/// `admin.sales.rma.custom_fields.update`: the field, an unchecked status or required flag
/// clearing it, and its options replaced.
pub async fn update(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let mut input = input();

    let code = format!("required|max:255|unique:rma_custom_fields,code,{id}");
    validate(&input, &rules(&code)).await?;

    for key in ["status", "is_required"] {
        if input.get(key).is_none_or(Value::is_null) {
            input[key] = json!(0);
        }
    }

    RmaCustomFieldUpdating { id }.dispatch().await?;

    let mut custom_field = RMACustomField::find_or_fail(id).await?;
    fill_fields!(custom_field.update(), &input).await?;

    RMACustomFieldOption::query()
        .filter(RMACustomFieldOption::rma_custom_field_id.eq(custom_field.id))
        .delete()
        .await?;

    create_options(&input, custom_field.id).await?;

    RmaCustomFieldUpdated { custom_field }.dispatch().await?;

    session.flash("success", trans("admin::app.sales.rma.custom-field.edit.success", &[]));

    Ok(routes::redirect("admin.sales.rma.custom_fields.index")?.into_response())
}

/// `$this->rmaCustomFieldRepository->delete($id)`.
async fn delete_custom_field(id: u32) -> laravel::Result<()> {
    RmaCustomFieldDeleting { id }.dispatch().await?;

    RMACustomField::find_or_fail(id).await?.delete().await?;

    RmaCustomFieldDeleted { id }.dispatch().await
}

/// `admin.sales.rma.custom_fields.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Ok(match delete_custom_field(id).await {
        Ok(()) => message("admin::app.sales.rma.custom-field.index.datagrid.delete-success"),
        Err(_) => failure("admin::app.catalog.attributes.delete-failed"),
    })
}

/// `admin.sales.rma.custom_fields.mass_update`: sets the status of the fields, without the
/// `MassUpdateRequest` validation the other RMA resources use.
pub async fn mass_update() -> laravel::Result<Response> {
    let input = input();

    for id in super::indices(&input) {
        RmaCustomFieldUpdating { id }.dispatch().await?;

        let mut custom_field = RMACustomField::find_or_fail(id).await?;
        custom_field.update().status(flag(&input["value"])).await?;

        RmaCustomFieldUpdated { custom_field }.dispatch().await?;
    }

    Ok(message("admin::app.sales.rma.custom-field.edit.success"))
}

/// `admin.sales.rma.custom_fields.mass_delete`: deletes the requested fields that still exist,
/// and says how many were already gone.
pub async fn mass_destroy() -> laravel::Result<Response> {
    let input = input();
    let requested = mass_destroy_indices(&input).await?;

    let existing: Vec<u32> = RMACustomField::query()
        .filter(RMACustomField::id.is_in(requested.clone()))
        .pluck(RMACustomField::id)
        .await?;

    for id in &existing {
        if delete_custom_field(*id).await.is_err() {
            return Ok(failure("admin::app.catalog.attributes.delete-failed"));
        }
    }

    Ok(mass_delete_message(
        requested.len(),
        existing.len(),
        "admin::app.sales.rma.custom-field.index.datagrid.mass-delete-partial",
        "admin::app.sales.rma.custom-field.index.datagrid.delete-success",
    ))
}
