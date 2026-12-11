//! The storefront: `packages/Webkul/Shop/src/Http/Controllers`.

pub mod api;
pub mod booking_products;
pub mod catalog;
pub mod checkout;
pub mod customers;
pub mod eu_withdrawals;
pub mod home;
pub mod pages;
pub mod products;
pub mod search;
pub mod sitemap;
pub mod web_mcp;

use laravel::prelude::*;
use serde_json::Value;

use crate::support::core;

/// `request()->all()`: the query string and the body the request carried, the body's values
/// over the query's.
pub fn input() -> Value {
    let core = core::current();
    let request = core.request();
    let mut input = request.query.clone();
    input.extend(request.input.clone());
    Value::Object(input)
}

/// `request()->boolean($key)`: PHP's `FILTER_VALIDATE_BOOLEAN` of the input.
pub fn boolean(input: &Value, key: &str) -> bool {
    match input.get(key) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() == Some(1.0),
        Some(Value::String(text)) => matches!(text.to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// `new JsonResource($array)` as a response: the array under `data`, unless it has a `data` key of
/// its own (`ResourceResponse::wrap`).
pub fn json_resource(value: Value) -> Response {
    json_resource_with_status(StatusCode::OK, value)
}

/// `(new JsonResource($array))->response()->setStatusCode($status)`.
pub fn json_resource_with_status(status: StatusCode, value: Value) -> Response {
    let wrapped = match value {
        Value::Object(map) if map.contains_key("data") => Value::Object(map),
        other => serde_json::json!({ "data": other }),
    };

    (status, Json(wrapped)).into_response()
}

/// `response()->json($data, $status)`.
pub fn json(status: StatusCode, value: Value) -> Response {
    (status, Json(value)).into_response()
}

/// `(int) $value`.
pub fn int(value: &Value) -> i64 {
    crate::product::data::to_number(value).map_or(0, |number| number.trunc() as i64)
}
