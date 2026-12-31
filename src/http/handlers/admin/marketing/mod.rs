//! `Webkul\Admin\Http\Controllers\Marketing`: promotions, communications and search & SEO.

pub mod communications;
pub mod promotions;
pub mod search_seo;

use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidationRule};
use serde_json::{Value, json};

use crate::http::input::Submitted;
use crate::support::translator::trans;

/// Laravel's `in:a,b`: the value, as PHP casts it to a string, is one of the choices.
pub struct InText(pub &'static [&'static str]);

impl ValidationRule for InText {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let text = match field.value.map(Submitted::of) {
            None => return Ok(()),
            Some(Submitted::String(text)) => text.to_owned(),
            Some(Submitted::Number(number)) => number.to_string(),
            Some(Submitted::Bool(flag)) => if flag { "1" } else { "" }.to_owned(),
            Some(_) => String::new(),
        };

        if self.0.contains(&text.as_str()) {
            Ok(())
        } else {
            Err(field.reject(trans("validation.in", &[])))
        }
    }
}

/// `new JsonResponse(['message' => $message], $status)`.
pub fn message_with_status(status: StatusCode, message: String) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

/// `request()->input($key)` as PHP truthiness reads it.
pub fn input_is_truthy(key: &str) -> bool {
    let core = crate::support::core::current();

    core.request()
        .input
        .get(key)
        .is_some_and(crate::support::core::config::is_truthy)
}

/// `$request->input($key)`.
pub fn input(key: &str) -> Value {
    let core = crate::support::core::current();

    core.request().input.get(key).cloned().unwrap_or(Value::Null)
}

/// `request()->id`: the row an update names in its body.
pub fn input_id() -> u32 {
    let id = match input("id") {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };

    id.and_then(|id| u32::try_from(id).ok()).unwrap_or_default()
}

/// The request's route parameter `id`, for the rules that ignore the row being updated.
pub fn route_id(request: &Request) -> Option<u32> {
    request
        .current_route()
        .and_then(|route| route.param("id"))
        .and_then(|id| id.parse::<u32>().ok())
}
