//! Port of `packages/Webkul/Admin/tests/Feature/Customers`.

use app::support::routes::Param;
use laravel::testing::{TestRequest, TestResponse};
use serde_json::Value;

use crate::support::form_fields;

mod customer_address;
mod customer_address_state;
mod customer_groups;
#[allow(clippy::module_inception)]
mod customers;
mod gdpr;
mod review;

/// `getJson($url)`.
fn get_json(request: TestRequest) -> TestRequest {
    request.header("accept", "application/json")
}

/// `getJson($url, ['X-Requested-With' => 'XMLHttpRequest'])`: the request a datagrid sends for its
/// records.
fn datagrid(request: TestRequest) -> TestRequest {
    get_json(request).header("x-requested-with", "XMLHttpRequest")
}

/// `assertOnlyJsonValidationErrors($fields)`: the fields have validation errors and no other does.
fn assert_only_json_validation_errors(response: &TestResponse, fields: &[&str]) {
    response.assert_invalid(fields);

    let errors = response.json()["errors"].clone();
    let mut failed: Vec<String> = errors
        .as_object()
        .map(|errors| errors.keys().cloned().collect())
        .unwrap_or_default();
    failed.sort();

    let mut expected: Vec<String> = fields.iter().map(|field| (*field).to_owned()).collect();
    expected.sort();

    assert_eq!(failed, expected, "expected validation errors for exactly {expected:?}");
}

/// The parameters `route($name, [...])` is given as a PHP array: each one fills its placeholder or
/// joins the query string, nested arrays as `a[b][0]` keys.
fn params(data: Value) -> Vec<Param> {
    form_fields(data)
        .into_iter()
        .map(|(key, value)| Param::Named(key, value))
        .collect()
}
