//! Port of `Webkul\Admin\Http\Controllers\Appearance`: the theme gallery and the section editor.

pub mod sections;
pub mod themes;

use laravel::prelude::*;
use serde_json::Value;

use crate::support::core;

/// `request()->all()`: the query string and the body, the body's values over the query's.
fn input() -> Value {
    let core = core::current();
    let request = core.request();

    let mut input = request.query.clone();
    input.extend(request.input.clone());

    Value::Object(input)
}

/// `request($key)`, as a string.
fn input_str(key: &str) -> Option<String> {
    match input().get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::Bool(true)) => Some("1".to_owned()),
        _ => None,
    }
}

/// `request()->boolean($key)`: PHP's `FILTER_VALIDATE_BOOLEAN` of the input.
fn input_bool(key: &str) -> bool {
    match input().get(key) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() == Some(1.0),
        Some(Value::String(text)) => matches!(text.to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// A request a controller stops early: `abort_unless($condition, $response)` with a response of
/// its own, or an error to render as usual.
enum Halt {
    Respond(Response),
    Fail(laravel::Error),
}

impl<E: Into<laravel::Error>> From<E> for Halt {
    fn from(error: E) -> Self {
        Halt::Fail(error.into())
    }
}

/// The controller action's outcome, the response it stopped with when it halted.
fn settle(outcome: Result<Response, Halt>) -> laravel::Result<Response> {
    match outcome {
        Ok(response) | Err(Halt::Respond(response)) => Ok(response),
        Err(Halt::Fail(error)) => Err(error),
    }
}

/// `new JsonResponse(['message' => trans($key)], $status)`.
fn json_message(status: u16, key: &str) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

    (
        status,
        Json(serde_json::json!({ "message": crate::support::translator::trans(key, &[]) })),
    )
        .into_response()
}
