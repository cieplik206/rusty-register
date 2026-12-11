//! Port of `packages/Webkul/Admin/tests/Feature/Reporting`.

use app::support::routes::Param;
use laravel::testing::TestResponse;
use serde_json::Value;

use crate::support::route_with;

mod customers_report;
mod product_report;
mod sales_report;

/// `route($name, [$key => $value, ...])`, each parameter joining the query string.
fn route_query(name: &str, query: &[(&str, &str)]) -> String {
    route_with(
        name,
        query
            .iter()
            .map(|(key, value)| Param::Named((*key).to_owned(), (*value).to_owned()))
            .collect(),
    )
}

/// `$response->json($path)`: the value at a dot-notation path of the JSON body.
fn json_at(response: &TestResponse, path: &str) -> Value {
    let pointer = format!("/{}", path.replace('.', "/"));

    response.json().pointer(&pointer).cloned().unwrap_or(Value::Null)
}

/// A JSON number, or numeric text as a decimal column comes out of the database.
fn as_number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text
            .parse()
            .unwrap_or_else(|_| panic!("expected a number, got {value}")),
        _ => panic!("expected a number, got {value}"),
    }
}

/// `$response->json($path)` as a number.
fn number(response: &TestResponse, path: &str) -> f64 {
    as_number(&json_at(response, path))
}

/// `collect($response->json($path))->sum($key)`.
fn sum(response: &TestResponse, path: &str, key: &str) -> f64 {
    match json_at(response, path) {
        Value::Array(rows) => rows.iter().map(|row| as_number(&row[key])).sum(),
        Value::Object(rows) => rows.values().map(|row| as_number(&row[key])).sum(),
        Value::Null => 0.0,
        value => panic!("expected an array at `{path}`, got {value}"),
    }
}

/// `assertDownload()`: the response is a download, whatever the file is called.
fn assert_download(response: &TestResponse) {
    let disposition = response.header("content-disposition").unwrap_or_default().to_owned();

    assert!(
        disposition.trim_start().to_lowercase().starts_with("attachment"),
        "expected the response to be a download, its Content-Disposition is {disposition:?}"
    );
}
