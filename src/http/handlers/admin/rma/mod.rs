//! `Webkul\Admin\Http\Controllers\Sales\RMA`: return requests and their reasons, statuses, rules
//! and custom fields.

pub mod custom_fields;
pub mod reasons;
pub mod requests;
pub mod rules;
pub mod statuses;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::shop::int;
use crate::http::validation::validate;
use crate::support::core::config::{display, is_truthy};
use crate::support::translator::trans;

pub(crate) use crate::http::handlers::shop::input;

/// `MassDestroyRequest`: `indices` names a list of records by id.
pub(crate) async fn mass_destroy_indices(input: &Value) -> laravel::Result<Vec<u32>> {
    validate(input, &[("indices", "required|array"), ("indices.*", "integer")]).await?;

    Ok(indices(input))
}

/// `MassUpdateRequest`: `indices` names a list of records by id, and `value` what to set.
pub(crate) async fn mass_update_indices(input: &Value) -> laravel::Result<Vec<u32>> {
    validate(
        input,
        &[
            ("indices", "required|array"),
            ("indices.*", "integer"),
            ("value", "required"),
        ],
    )
    .await?;

    Ok(indices(input))
}

/// `request()->input('indices')` as ids.
pub(crate) fn indices(input: &Value) -> Vec<u32> {
    let values: Vec<&Value> = match &input["indices"] {
        Value::Array(values) => values.iter().collect(),
        Value::Object(values) => values.values().collect(),
        _ => Vec::new(),
    };

    values
        .into_iter()
        .filter_map(|value| u32::try_from(int(value)).ok())
        .collect()
}

/// `new JsonResponse(['message' => trans($key)])`.
pub(crate) fn message(key: &str) -> Response {
    Json(json!({ "message": trans(key, &[]) })).into_response()
}

/// `new JsonResponse(['message' => trans($key)], 500)`.
pub(crate) fn failure(key: &str) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "message": trans(key, &[]) })),
    )
        .into_response()
}

/// The answer of a mass delete that skips the requested ids already gone: the partial message
/// naming how many were deleted and skipped, else the success message.
pub(crate) fn mass_delete_message(requested: usize, deleted: usize, partial_key: &str, success_key: &str) -> Response {
    let skipped = requested - deleted;

    let message = if skipped > 0 {
        trans(
            partial_key,
            &[("deleted", &deleted.to_string()), ("skipped", &skipped.to_string())],
        )
    } else {
        trans(success_key, &[])
    };

    Json(json!({ "message": message })).into_response()
}

/// A boolean column from a request value (`'status' => request('status')`).
pub(crate) fn flag(value: &Value) -> bool {
    is_truthy(value)
}

/// A nullable text column from a request value.
pub(crate) fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        value => Some(display(value)),
    }
}

/// A nullable integer column from a request value.
pub(crate) fn integer(value: &Value) -> Option<i32> {
    match value {
        Value::Null => None,
        Value::String(text) if text.trim().is_empty() => None,
        value => i32::try_from(int(value)).ok(),
    }
}
