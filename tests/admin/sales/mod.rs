//! Port of `packages/Webkul/Admin/tests/Feature/Sales`.

use app::models::sales::{Invoice, Order, Refund, Shipment};
use app::support::routes::Param;
use laravel::testing::{TestRequest, TestResponse};
use serde_json::Value;

use crate::support::form_fields;

mod booking;
mod data_grid_dates;
mod data_grid_escaping;
mod document_scope;
mod eu_withdrawal_data_grid;
mod invoice;
mod order_view;
mod orders;
mod payment_history;
mod refund;
mod rma;
mod shipment;
mod transaction;

/// `getJson($url)`, `postJson($url)` and the like: a request that wants JSON back.
fn get_json(request: TestRequest) -> TestRequest {
    request.header("accept", "application/json")
}

/// `getJson($url, ['X-Requested-With' => 'XMLHttpRequest'])`: the request a datagrid sends for its
/// records.
fn datagrid(request: TestRequest) -> TestRequest {
    get_json(request).header("x-requested-with", "XMLHttpRequest")
}

/// The parameters `route($name, [...])` is given as a PHP array: each one fills its placeholder or
/// joins the query string, nested arrays as `a[b][0]` keys.
fn params(data: Value) -> Vec<Param> {
    form_fields(data)
        .into_iter()
        .map(|(key, value)| Param::Named(key, value))
        .collect()
}

/// `assertOnlyJsonValidationErrors($fields)`: the fields have validation errors and no other does.
fn assert_only_json_validation_errors(response: &TestResponse, fields: &[&str]) {
    response.assert_invalid(fields);

    let mut failed: Vec<String> = response.json()["errors"]
        .as_object()
        .map(|errors| errors.keys().cloned().collect())
        .unwrap_or_default();
    failed.sort();

    let mut expected: Vec<String> = fields.iter().map(|field| (*field).to_owned()).collect();
    expected.sort();

    assert_eq!(failed, expected, "expected validation errors for exactly {expected:?}");
}

/// `$order->invoices()->count()`.
async fn invoice_count(order: &Order) -> laravel::Result<u64> {
    Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .count()
        .await
}

/// `$order->shipments()->count()`.
async fn shipment_count(order: &Order) -> laravel::Result<u64> {
    Shipment::query().filter(Shipment::order_id.eq(order.id)).count().await
}

/// `$order->refunds()->count()`.
async fn refund_count(order: &Order) -> laravel::Result<u64> {
    Refund::query()
        .filter(Refund::order_id.eq(Some(order.id)))
        .count()
        .await
}
