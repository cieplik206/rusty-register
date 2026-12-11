//! The `responsecache.*` configuration Bagisto's page cache runs on.

use serde_json::{Value, json};

use crate::support::core::config;

/// `config(['responsecache.enabled' => $enabled])`: the deployment switch of the page cache.
pub fn set_enabled(enabled: bool) {
    config::set("responsecache.enabled", json!(enabled));
}

/// `config(['responsecache.cache.lifetime_in_seconds' => $seconds])`.
pub fn set_lifetime_in_seconds(seconds: u64) {
    config::set("responsecache.cache.lifetime_in_seconds", json!(seconds));
}

/// `config(['responsecache.cache.store' => $store])`.
pub fn set_store(store: &str) {
    config::set("responsecache.cache.store", json!(store));
}

/// `config('responsecache.enabled')`.
pub fn enabled() -> bool {
    config::get("responsecache.enabled").is_some_and(config::is_truthy)
}

/// `(int) config('responsecache.cache.lifetime_in_seconds')`.
pub fn lifetime_in_seconds() -> u64 {
    match config::get("responsecache.cache.lifetime_in_seconds") {
        Some(Value::Number(number)) => number
            .as_u64()
            .or_else(|| number.as_f64().map(|seconds| seconds.max(0.0) as u64))
            .unwrap_or_default(),
        Some(Value::String(text)) => leading_integer(text).max(0) as u64,
        _ => 0,
    }
}

/// `config('responsecache.cache.store')`, the store the pages are kept in.
pub fn store() -> String {
    config::get("responsecache.cache.store")
        .and_then(Value::as_str)
        .unwrap_or("file")
        .to_owned()
}

/// `config('responsecache.cache.tag')`.
pub fn tag() -> String {
    config::get("responsecache.cache.tag")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `config('responsecache.bypass.header_name')` and `header_value`, when both are set.
pub fn bypass_header() -> Option<(String, String)> {
    let name = config::get("responsecache.bypass.header_name").filter(|value| config::is_truthy(value))?;
    let value = config::get("responsecache.bypass.header_value").filter(|value| config::is_truthy(value))?;

    Some((config::display(name), config::display(value)))
}

/// `config('responsecache.debug.enabled')`.
pub fn debug_enabled() -> bool {
    config::get("responsecache.debug.enabled").is_some_and(config::is_truthy)
}

/// `config('responsecache.debug.<name>')`: the name of a debug header.
pub fn debug_header(name: &str) -> Option<String> {
    config::get(&format!("responsecache.debug.{name}"))
        .and_then(Value::as_str)
        .filter(|header| !header.is_empty())
        .map(str::to_owned)
}

/// PHP's `(int) $text`: the leading integer of the text, `0` when it starts with none.
pub(crate) fn leading_integer(text: &str) -> i64 {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };

    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

    digits.parse::<i64>().map_or(0, |number| sign * number)
}
