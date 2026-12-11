//! `Webkul\Admin\Http\Controllers\Catalog`: the admin panel's catalog.

pub mod attributes;
pub mod categories;
pub mod families;
pub mod presentation;
mod product_edit;
pub mod product_options;
pub mod products;

use serde_json::{Map, Value};

use crate::support::core;

/// `MassDestroyRequest`.
#[laravel::input]
#[validate(anyone)]
pub struct MassDestroyRequest {
    #[validate(required)]
    pub indices: Vec<u32>,
}

/// `MassUpdateRequest`.
#[laravel::input]
#[validate(anyone)]
pub struct MassUpdateRequest {
    #[validate(required)]
    pub indices: Vec<u32>,
    #[validate(required)]
    pub value: Value,
}

/// `request()->all()`.
pub fn request_all() -> Map<String, Value> {
    core::current().request().input.clone()
}

/// `request()->boolean($key)`: `true`, `1`, `"1"`, `"true"`, `"on"` and `"yes"` are true.
pub fn request_boolean(key: &str) -> bool {
    core::current()
        .request()
        .input
        .get(key)
        .is_some_and(is_php_boolean_true)
}

/// `request()->has($key)`.
pub fn request_has(key: &str) -> bool {
    core::current().request().input.contains_key(key)
}

/// What `filter_var($value, FILTER_VALIDATE_BOOLEAN)` reads as true.
pub fn is_php_boolean_true(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() == Some(1.0),
        Value::String(text) => matches!(text.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}
