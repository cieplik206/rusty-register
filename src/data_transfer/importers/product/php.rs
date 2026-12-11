//! The PHP functions the product importer reads its option columns with.

use serde_json::{Map, Value};

use super::Row;
use crate::data_transfer::source::{php_string, php_truthy};
use crate::support::routes::urldecode;

/// `parse_str(str_replace(',', '&', $text), $result)`: an option column's `key=value` pairs.
pub fn parse_options(text: &str) -> Map<String, Value> {
    parse_str(&text.replace(',', "&"))
}

/// `parse_str($query, $result)`: the query's variables, with `name[]` and `name[key]` building
/// arrays and the spaces and dots of a name turned into underscores.
pub fn parse_str(query: &str) -> Map<String, Value> {
    let mut result = Map::new();

    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }

        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let name = urldecode(name);
        let value = Value::String(urldecode(value));

        let (base, indices) = split_name(name.trim_start_matches(' '));

        if base.is_empty() {
            continue;
        }

        assign(&mut result, base, &indices, value);
    }

    result
}

/// A variable's name, split into its base name and the keys of its `[...]` parts.
fn split_name(name: &str) -> (String, Vec<String>) {
    let normalize = |base: &str| -> String {
        base.chars()
            .map(|character| if matches!(character, ' ' | '.') { '_' } else { character })
            .collect()
    };

    let Some(open) = name.find('[') else {
        return (normalize(name), Vec::new());
    };

    if !name[open..].contains(']') {
        let mut base = normalize(&name[..open]);
        base.push('_');
        base.push_str(&name[open + 1..]);

        return (base, Vec::new());
    }

    let base = normalize(&name[..open]);
    let mut indices = Vec::new();
    let mut rest = &name[open..];

    while let Some(inner) = rest.strip_prefix('[') {
        let Some(close) = inner.find(']') else {
            break;
        };

        indices.push(inner[..close].to_owned());
        rest = &inner[close + 1..];
    }

    (base, indices)
}

/// `$result[$base][$index]... = $value`, where an empty index appends.
fn assign(target: &mut Map<String, Value>, key: String, indices: &[String], value: Value) {
    let Some((index, rest)) = indices.split_first() else {
        target.insert(key, value);
        return;
    };

    let entry = target.entry(key).or_insert_with(|| Value::Object(Map::new()));

    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }

    let Value::Object(inner) = entry else {
        return;
    };

    let index = if index.is_empty() {
        next_index(inner).to_string()
    } else {
        index.clone()
    };

    assign(inner, index, rest, value);
}

/// The key `$array[] = ..` appends with: one past the largest integer key.
fn next_index(array: &Map<String, Value>) -> i64 {
    array
        .keys()
        .filter_map(|key| key.parse::<i64>().ok())
        .max()
        .map_or(0, |max| max + 1)
}

/// `$rowData[$key]`: a missing key is PHP's "Undefined array key" warning, which Laravel
/// raises as an `ErrorException`.
pub fn key<'a>(row: &'a Row, key: &str) -> laravel::Result<&'a Value> {
    row.get(key).ok_or_else(|| undefined_key(key))
}

pub fn undefined_key(key: &str) -> laravel::Error {
    laravel::Error::msg(format!("Undefined array key \"{key}\""))
}

/// `$rowData[$key]` as text, failing like PHP on a missing key.
pub fn text(row: &Row, name: &str) -> laravel::Result<String> {
    key(row, name).map(php_string)
}

/// `$rowData[$key] ?? null` as text.
pub fn text_or_empty(row: &Row, name: &str) -> String {
    row.get(name).map(php_string).unwrap_or_default()
}

/// `empty($rowData[$key])`.
pub fn is_empty(row: &Row, name: &str) -> bool {
    !row.get(name).is_some_and(php_truthy)
}

/// `implode('|', array_filter($values))`.
pub fn filter_join(values: &[Value]) -> String {
    values
        .iter()
        .filter(|value| php_truthy(value))
        .map(php_string)
        .collect::<Vec<_>>()
        .join("|")
}

/// `(int) $value`: the leading integer of the text.
pub fn int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().unwrap_or_default() as i64),
        Value::Bool(flag) => i64::from(*flag),
        Value::String(text) => leading_number(text).map_or(0, |number| number as i64),
        _ => 0,
    }
}

/// `(float) $value`: the leading number of the text.
pub fn float(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        Value::String(text) => leading_number(text).unwrap_or_default(),
        _ => 0.0,
    }
}

fn leading_number(text: &str) -> Option<f64> {
    let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let mut end = 0;
    let mut seen_digit = false;
    let mut seen_dot = false;
    let mut seen_exponent = false;
    let bytes = text.as_bytes();

    while end < bytes.len() {
        match bytes[end] {
            b'+' | b'-' if end == 0 || matches!(bytes[end - 1], b'e' | b'E') => {}
            b'0'..=b'9' => seen_digit = true,
            b'.' if !seen_dot && !seen_exponent => seen_dot = true,
            b'e' | b'E' if seen_digit && !seen_exponent => seen_exponent = true,
            _ => break,
        }

        end += 1;
    }

    let mut candidate = &text[..end];

    while !candidate.is_empty() && candidate.parse::<f64>().is_err() {
        candidate = &candidate[..candidate.len() - 1];
    }

    candidate.parse().ok()
}

/// `trim($text)`.
pub fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// PHP's `empty()` of a value.
pub fn empty(value: Option<&Value>) -> bool {
    !value.is_some_and(php_truthy)
}

/// `isset($array[$key])`: present and not null.
pub fn isset(array: &Map<String, Value>, key: &str) -> bool {
    array.get(key).is_some_and(|value| !value.is_null())
}
