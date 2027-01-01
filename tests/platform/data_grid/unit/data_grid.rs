//! Port of `DataGrid/tests/Unit/DataGridTest.php`.
//!
//! `request()->replace($request)` and `$grid->process()` are `DataGrid::process($request)`, which
//! answers the JSON payload (`getData(true)`) or the export to download. The grid's string events
//! are `DataGridEvent`s carrying the event name. `Excel::fake()`/`assertDownloaded` become a look
//! at the `GridResponse::Download` the grid answers with: its file name and its export.
//! `ValidationException` is the `InvalidInput` the request validation fails with. PHP's
//! container resolves any grid class for `datagrid()`; in Rust the fixture grid is registered
//! under its class first.

use std::any::type_name;

use app::data_grid::{
    self, DataGrid, DataGridEvent, Grid, GridResponse, GridState, InvalidColumnExpression, InvalidDataGrid,
};
use app::models::cart_rule::CartRule;
use laravel::db::{self, Builder};
use laravel::event;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::data_grid::fixtures::CartRuleFixtureDataGrid;
use crate::support::assert_price;

/// `beforeEach`: the batch marker the fixture grid scopes to.
fn batch() -> String {
    laravel::str::uuid().to_string()
}

/// Create a cart rule carrying the batch marker the fixture grid scopes to.
async fn fixture_rule(batch: &str) -> laravel::Result<CartRule> {
    create!(CartRule::factory() { description: batch }).await
}

/// `'2024-03-15 00:00:00'` as the instant the column stores.
fn at(date_time: &str) -> Timestamp {
    format!("{}Z", date_time.replace(' ', "T"))
        .parse()
        .expect("a valid date time")
}

/// Process a grid against the given request parameters and return the JSON payload.
async fn process_grid(grid: &mut DataGrid, request: Value) -> laravel::Result<Value> {
    match grid.process(request).await? {
        GridResponse::Json(payload) => Ok(payload),
        GridResponse::Download(_) => panic!("the grid answered with a download"),
    }
}

/// Process the fixture grid for one batch with the given request parameters and return the JSON
/// payload.
async fn run_fixture_grid(batch: &str, request: Value) -> laravel::Result<Value> {
    process_grid(&mut CartRuleFixtureDataGrid::data_grid(Some(batch)), request).await
}

/// Ids of the records in a grid payload, in the order the grid returned them.
fn record_ids(payload: &Value) -> Vec<Value> {
    array_column(&payload["records"], "rule_id")
}

/// `array_column($array, $key)`.
fn array_column(array: &Value, key: &str) -> Vec<Value> {
    array
        .as_array()
        .map(|items| items.iter().filter_map(|item| item.get(key).cloned()).collect())
        .unwrap_or_default()
}

/// `expect($actual)->toMatchArray($expected)`: every key of `expected` holds the same value in
/// `actual`.
fn assert_match_array(actual: &Value, expected: Value) {
    for (key, value) in expected.as_object().expect("the expected array has keys") {
        assert_eq!(actual.get(key), Some(value), "`{key}` of {actual}");
    }
}

/// The error a grid run failed with.
fn grid_error(result: laravel::Result<Value>) -> laravel::Error {
    match result {
        Ok(payload) => panic!("the grid answered {payload}"),
        Err(error) => error,
    }
}

// ============================================================================
// Payload
// ============================================================================

#[laravel::test]
async fn should_return_the_payload_shape_with_the_default_pagination_meta(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    fixture_rule(&batch).await?;

    let payload = run_fixture_grid(&batch, json!({})).await?;

    assert_eq!(
        laravel::crypt::decrypt_string(payload["id"].as_str().unwrap_or_default())?,
        type_name::<CartRuleFixtureDataGrid>()
    );
    assert_eq!(
        array_column(&payload["columns"], "index"),
        vec![
            json!("rule_id"),
            json!("name"),
            json!("action_type"),
            json!("discount_amount"),
            json!("sort_order"),
            json!("status"),
            json!("starts_from"),
            json!("created_at"),
        ]
    );
    assert_eq!(
        payload["columns"][2]["filterable_options"],
        json!([
            { "label": "Percentage", "value": "by_percent" },
            { "label": "Fixed", "value": "by_fixed" },
        ])
    );
    assert_eq!(payload["actions"].as_array().map(Vec::len), Some(2));
    assert_match_array(
        &payload["actions"][0],
        json!({ "index": "edit", "icon": "icon-edit", "title": "Edit", "method": "GET" }),
    );
    assert_eq!(payload["mass_actions"].as_array().map(Vec::len), Some(2));
    assert_eq!(payload["records"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        payload["meta"],
        json!({
            "primary_column": "rule_id",
            "from": 1,
            "to": 1,
            "total": 1,
            "per_page_options": [10, 20, 30, 40, 50],
            "per_page": 10,
            "current_page": 1,
            "last_page": 1,
        })
    );
    Ok(())
}

#[laravel::test]
async fn should_expose_the_mass_actions_with_their_options(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    assert_eq!(
        run_fixture_grid(&batch, json!({})).await?["mass_actions"],
        json!([
            {
                "icon": "icon-delete",
                "title": "Delete",
                "method": "POST",
                "url": "/rules/mass-delete",
                "options": [],
            },
            {
                "icon": "",
                "title": "Update Status",
                "method": "POST",
                "url": "/rules/mass-update",
                "options": [
                    { "label": "Active", "value": 1 },
                    { "label": "Inactive", "value": 0 },
                ],
            },
        ])
    );
    Ok(())
}

#[laravel::test]
async fn should_dispatch_lifecycle_events_named_after_the_snake_cased_grid(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    fixture_rule(&batch).await?;

    let events = event::fake().only::<DataGridEvent>();

    run_fixture_grid(&batch, json!({})).await?;

    let dispatched = |name: &str| {
        events
            .dispatched::<DataGridEvent>()
            .iter()
            .filter(|event| event.name == name)
            .count()
    };

    assert!(dispatched("datagrid.cart_rule_fixture_data_grid.prepare.before") > 0);

    assert_eq!(dispatched("datagrid.cart_rule_fixture_data_grid.columns.add.after"), 8);

    assert!(dispatched("datagrid.cart_rule_fixture_data_grid.process_request.after") > 0);
    Ok(())
}

// ============================================================================
// Records
// ============================================================================

#[laravel::test]
async fn should_apply_column_closures_and_strip_tags_from_record_values(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    create!(CartRule::factory() {
        description: batch.as_str(),
        name: "<b>bold</b> rule",
        status: false,
    })
    .await?;

    let payload = run_fixture_grid(&batch, json!({})).await?;
    let record = &payload["records"][0];

    assert_eq!(record["name"], "bold rule");
    assert_eq!(record["status"], "inactive");
    Ok(())
}

#[laravel::test]
async fn should_attach_the_row_actions_whose_condition_passes_to_each_record(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let active = create!(CartRule::factory() {
        description: batch.as_str(),
        name: "active rule",
        status: true,
    })
    .await?;

    let inactive = create!(CartRule::factory() {
        description: batch.as_str(),
        name: "inactive rule",
        status: false,
    })
    .await?;

    let payload = run_fixture_grid(&batch, json!({})).await?;
    let record = |id: u32| {
        payload["records"]
            .as_array()
            .and_then(|records| records.iter().find(|record| record["rule_id"] == json!(id)))
            .cloned()
            .unwrap_or(Value::Null)
    };

    assert_eq!(
        record(active.id)["actions"],
        json!([
            { "index": "edit", "icon": "icon-edit", "title": "Edit", "method": "GET", "url": format!("/rules/{}/edit", active.id) },
        ])
    );
    assert_eq!(
        record(inactive.id)["actions"],
        json!([
            { "index": "edit", "icon": "icon-edit", "title": "Edit", "method": "GET", "url": format!("/rules/{}/edit", inactive.id) },
            { "index": "action_2", "icon": "icon-delete", "title": "Delete inactive rule", "method": "DELETE", "url": format!("/rules/{}", inactive.id) },
        ])
    );
    Ok(())
}

// ============================================================================
// Sorting
// ============================================================================

#[laravel::test]
async fn should_sort_by_the_primary_column_descending_by_default(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let first = fixture_rule(&batch).await?;

    let second = fixture_rule(&batch).await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({})).await?),
        vec![json!(second.id), json!(first.id)]
    );
    Ok(())
}

#[laravel::test]
async fn should_sort_by_a_requested_sortable_column_in_the_requested_order(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let bravo = create!(CartRule::factory() { description: batch.as_str(), name: "bravo" }).await?;

    let alpha = create!(CartRule::factory() { description: batch.as_str(), name: "alpha" }).await?;

    let charlie = create!(CartRule::factory() { description: batch.as_str(), name: "charlie" }).await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "sort": { "column": "name", "order": "asc" } })).await?),
        vec![json!(alpha.id), json!(bravo.id), json!(charlie.id)]
    );
    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "sort": { "column": "name", "order": "desc" } })).await?),
        vec![json!(charlie.id), json!(bravo.id), json!(alpha.id)]
    );
    Ok(())
}

#[laravel::test]
async fn should_ignore_a_sort_on_a_column_that_is_not_sortable(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let first = create!(CartRule::factory() { description: batch.as_str(), action_type: "by_percent" }).await?;

    let second = create!(CartRule::factory() { description: batch.as_str(), action_type: "by_fixed" }).await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "sort": { "column": "action_type", "order": "asc" } })).await?),
        vec![json!(first.id), json!(second.id)]
    );
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_default_sort_order_for_an_unknown_order(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let first = create!(CartRule::factory() { description: batch.as_str(), name: "bravo" }).await?;

    let second = create!(CartRule::factory() { description: batch.as_str(), name: "alpha" }).await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "sort": { "column": "name", "order": "sideways" } })).await?),
        vec![json!(first.id), json!(second.id)]
    );
    Ok(())
}

// ============================================================================
// Pagination
// ============================================================================

#[laravel::test]
async fn should_paginate_with_the_requested_page_size_and_page(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let mut rules = Vec::new();
    for _ in 1..=5 {
        rules.push(fixture_rule(&batch).await?);
    }

    let payload = run_fixture_grid(&batch, json!({ "pagination": { "per_page": "2", "page": "2" } })).await?;

    assert_eq!(record_ids(&payload), vec![json!(rules[2].id), json!(rules[1].id)]);
    assert_match_array(
        &payload["meta"],
        json!({
            "from": 3,
            "to": 4,
            "total": 5,
            "per_page": 2,
            "current_page": 2,
            "last_page": 3,
        }),
    );
    Ok(())
}

#[laravel::test]
async fn should_honour_the_page_size_and_options_configured_on_the_grid(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    for _ in 1..=3 {
        fixture_rule(&batch).await?;
    }

    let mut grid = CartRuleFixtureDataGrid::data_grid(Some(&batch));

    grid.set_items_per_page(2);

    grid.set_per_page_options(vec![2, 4]);

    let payload = process_grid(&mut grid, json!({})).await?;

    assert_eq!(payload["records"].as_array().map(Vec::len), Some(2));
    assert_match_array(
        &payload["meta"],
        json!({
            "per_page_options": [2, 4],
            "per_page": 2,
            "last_page": 2,
        }),
    );
    Ok(())
}

// ============================================================================
// Filtering
// ============================================================================

#[laravel::test]
async fn should_filter_a_text_column_by_a_partial_match_and_combine_several_values(
    _app: Application,
) -> laravel::Result<()> {
    let batch = batch();

    let alpha = create!(CartRule::factory() { description: batch.as_str(), name: "alpha rule" }).await?;

    let beta = create!(CartRule::factory() { description: batch.as_str(), name: "beta rule" }).await?;

    create!(CartRule::factory() { description: batch.as_str(), name: "gamma rule" }).await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "filters": { "name": "alph" } })).await?),
        vec![json!(alpha.id)]
    );
    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "filters": { "name": ["alpha", "beta"] } })).await?),
        vec![json!(beta.id), json!(alpha.id)]
    );
    Ok(())
}

#[laravel::test]
async fn should_filter_a_dropdown_text_column_by_its_exact_value(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let fixed = create!(CartRule::factory() { description: batch.as_str(), action_type: "by_fixed" }).await?;

    create!(CartRule::factory() { description: batch.as_str(), action_type: "by_percent" }).await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "filters": { "action_type": "by_fixed" } })).await?),
        vec![json!(fixed.id)]
    );
    assert_eq!(
        run_fixture_grid(&batch, json!({ "filters": { "action_type": "by_" } })).await?["records"],
        json!([])
    );
    Ok(())
}

async fn filters_an_integer_column(filter: Value, expected_orders: Value) -> laravel::Result<()> {
    let batch = batch();

    for sort_order in [1u32, 5, 10] {
        create!(CartRule::factory() { description: batch.as_str(), sort_order: sort_order }).await?;
    }

    let payload = run_fixture_grid(
        &batch,
        json!({
            "filters": { "sort_order": filter },
            "sort": { "column": "sort_order", "order": "asc" },
        }),
    )
    .await?;

    assert_eq!(
        Value::Array(array_column(&payload["records"], "sort_order")),
        expected_orders
    );
    Ok(())
}

#[laravel::test]
async fn should_filter_an_integer_column_by_an_exact_value_an_operator_or_a_range__dataset_exact(
    _app: Application,
) -> laravel::Result<()> {
    filters_an_integer_column(json!("5"), json!([5])).await
}

#[laravel::test]
async fn should_filter_an_integer_column_by_an_exact_value_an_operator_or_a_range__dataset_greater_or_equal(
    _app: Application,
) -> laravel::Result<()> {
    filters_an_integer_column(json!(">= 5"), json!([5, 10])).await
}

#[laravel::test]
async fn should_filter_an_integer_column_by_an_exact_value_an_operator_or_a_range__dataset_less_than(
    _app: Application,
) -> laravel::Result<()> {
    filters_an_integer_column(json!("< 5"), json!([1])).await
}

#[laravel::test]
async fn should_filter_an_integer_column_by_an_exact_value_an_operator_or_a_range__dataset_range(
    _app: Application,
) -> laravel::Result<()> {
    filters_an_integer_column(json!("1 - 5"), json!([1, 5])).await
}

#[laravel::test]
async fn should_filter_an_integer_column_by_an_exact_value_an_operator_or_a_range__dataset_several(
    _app: Application,
) -> laravel::Result<()> {
    filters_an_integer_column(json!(["< 5", "10"]), json!([1, 10])).await
}

async fn filters_a_decimal_column(filter: &str, expected_amounts: &[f64]) -> laravel::Result<()> {
    let batch = batch();

    for amount in [2.5, 7.5, 12.5] {
        create!(CartRule::factory() {
            description: batch.as_str(),
            discount_amount: Decimal::try_from(amount).expect("a decimal amount"),
        })
        .await?;
    }

    let payload = run_fixture_grid(
        &batch,
        json!({
            "filters": { "discount_amount": filter },
            "sort": { "column": "discount_amount", "order": "asc" },
        }),
    )
    .await?;

    let amounts = array_column(&payload["records"], "discount_amount");

    assert_eq!(amounts.len(), expected_amounts.len());
    for (amount, expected) in amounts.iter().zip(expected_amounts) {
        let amount = match amount {
            Value::String(amount) => amount.parse::<f64>().expect("a numeric amount"),
            amount => amount.as_f64().expect("a numeric amount"),
        };

        assert_price(*expected, amount, None);
    }
    Ok(())
}

#[laravel::test]
async fn should_filter_a_decimal_column_by_an_exact_value_an_operator_or_a_range__dataset_exact(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_decimal_column("7.5", &[7.5]).await
}

#[laravel::test]
async fn should_filter_a_decimal_column_by_an_exact_value_an_operator_or_a_range__dataset_greater_than(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_decimal_column("> 7.5", &[12.5]).await
}

#[laravel::test]
async fn should_filter_a_decimal_column_by_an_exact_value_an_operator_or_a_range__dataset_less_or_equal(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_decimal_column("<= 7.5", &[2.5, 7.5]).await
}

#[laravel::test]
async fn should_filter_a_decimal_column_by_an_exact_value_an_operator_or_a_range__dataset_range(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_decimal_column("5 - 10", &[7.5]).await
}

async fn filters_a_boolean_column(filter: Value, expected_statuses: Value) -> laravel::Result<()> {
    let batch = batch();

    create!(CartRule::factory() { description: batch.as_str(), status: true }).await?;

    create!(CartRule::factory() { description: batch.as_str(), status: false }).await?;

    let payload = run_fixture_grid(&batch, json!({ "filters": { "status": filter } })).await?;

    assert_eq!(
        Value::Array(array_column(&payload["records"], "status")),
        expected_statuses
    );
    Ok(())
}

#[laravel::test]
async fn should_filter_a_boolean_column_by_its_dropdown_value__dataset_active(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_boolean_column(json!("1"), json!(["active"])).await
}

#[laravel::test]
async fn should_filter_a_boolean_column_by_its_dropdown_value__dataset_inactive(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_boolean_column(json!("0"), json!(["inactive"])).await
}

#[laravel::test]
async fn should_filter_a_boolean_column_by_its_dropdown_value__dataset_both(_app: Application) -> laravel::Result<()> {
    filters_a_boolean_column(json!(["1", "0"]), json!(["inactive", "active"])).await
}

async fn filters_a_date_column(filter: Value, expected_names: Value) -> laravel::Result<()> {
    let batch = batch();

    create!(CartRule::factory() {
        description: batch.as_str(),
        name: "march",
        starts_from: at("2024-03-15 00:00:00"),
    })
    .await?;

    create!(CartRule::factory() {
        description: batch.as_str(),
        name: "april",
        starts_from: at("2024-04-20 09:30:00"),
    })
    .await?;

    create!(CartRule::factory() {
        description: batch.as_str(),
        name: "today",
        starts_from: laravel::now().timestamp(),
    })
    .await?;

    let payload = run_fixture_grid(
        &batch,
        json!({
            "filters": { "starts_from": filter },
            "sort": { "column": "starts_from", "order": "asc" },
        }),
    )
    .await?;

    assert_eq!(Value::Array(array_column(&payload["records"], "name")), expected_names);
    Ok(())
}

#[laravel::test]
async fn should_filter_a_date_column_by_a_range_an_open_ended_range_or_a_named_range__dataset_closed_range(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_date_column(json!([["2024-03-01", "2024-04-30"]]), json!(["march", "april"])).await
}

#[laravel::test]
async fn should_filter_a_date_column_by_a_range_an_open_ended_range_or_a_named_range__dataset_from_only(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_date_column(json!([["2024-04-01", ""]]), json!(["april", "today"])).await
}

#[laravel::test]
async fn should_filter_a_date_column_by_a_range_an_open_ended_range_or_a_named_range__dataset_to_only(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_date_column(json!([["", "2024-03-31"]]), json!(["march"])).await
}

#[laravel::test]
async fn should_filter_a_date_column_by_a_range_an_open_ended_range_or_a_named_range__dataset_single_day(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_date_column(json!("2024-03-15"), json!(["march"])).await
}

#[laravel::test]
async fn should_filter_a_date_column_by_a_range_an_open_ended_range_or_a_named_range__dataset_named_range(
    _app: Application,
) -> laravel::Result<()> {
    filters_a_date_column(json!("today"), json!(["today"])).await
}

#[laravel::test]
async fn should_filter_a_datetime_column_by_a_range_that_carries_times(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let morning = create!(CartRule::factory() {
        description: batch.as_str(),
        created_at: at("2024-05-01 08:00:00"),
    })
    .await?;

    create!(CartRule::factory() {
        description: batch.as_str(),
        created_at: at("2024-05-01 18:00:00"),
    })
    .await?;

    // The range is on the clock of the application, five and a half hours ahead of UTC.
    let payload = run_fixture_grid(
        &batch,
        json!({ "filters": { "created_at": [["2024-05-01 13:00:00", "2024-05-01 14:00:00"]] } }),
    )
    .await?;

    assert_eq!(record_ids(&payload), vec![json!(morning.id)]);
    Ok(())
}

#[laravel::test]
async fn should_search_every_searchable_column_with_the_all_filter(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let needle = laravel::str::random(8);

    let matching = create!(CartRule::factory() {
        description: batch.as_str(),
        name: format!("rule {needle}"),
    })
    .await?;

    create!(CartRule::factory() {
        description: batch.as_str(),
        name: "other rule",
        action_type: needle.as_str(),
    })
    .await?;

    assert_eq!(
        record_ids(&run_fixture_grid(&batch, json!({ "filters": { "all": needle } })).await?),
        vec![json!(matching.id)]
    );
    Ok(())
}

#[laravel::test]
async fn should_map_a_filter_onto_its_query_column_through_add_filter(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    let rule = fixture_rule(&batch).await?;

    fixture_rule(&batch).await?;

    let mut grid = CartRuleFixtureDataGrid::data_grid(Some(&batch));

    let payload = process_grid(&mut grid, json!({ "filters": { "rule_id": rule.id.to_string() } })).await?;

    let column = grid
        .columns()
        .iter()
        .find(|column| column.index() == "rule_id")
        .expect("the grid has a rule_id column");

    assert_eq!(column.column_name(), "cart_rules.id");
    assert_eq!(record_ids(&payload), vec![json!(rule.id)]);
    Ok(())
}

#[laravel::test]
async fn should_ignore_a_filter_on_a_column_the_grid_does_not_declare(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    fixture_rule(&batch).await?;

    fixture_rule(&batch).await?;

    assert_eq!(
        run_fixture_grid(&batch, json!({ "filters": { "unknown": "value" } })).await?["records"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    Ok(())
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    fixture_rule(&batch).await?;

    let error = grid_error(run_fixture_grid(&batch, json!({ "filters": { "sort_order": 5 } })).await);

    assert!(error.is::<InvalidColumnExpression>(), "unexpected error: {error}");
    Ok(())
}

// ============================================================================
// Request Validation
// ============================================================================

async fn validates_the_request_parameters(request: Value) -> laravel::Result<()> {
    let batch = batch();

    let error = grid_error(run_fixture_grid(&batch, request).await);

    assert!(error.is::<InvalidInput>(), "unexpected error: {error}");
    Ok(())
}

#[laravel::test]
async fn should_validate_the_request_parameters__dataset_filters_must_be_an_array(
    _app: Application,
) -> laravel::Result<()> {
    validates_the_request_parameters(json!({ "filters": "name" })).await
}

#[laravel::test]
async fn should_validate_the_request_parameters__dataset_sort_must_be_an_array(
    _app: Application,
) -> laravel::Result<()> {
    validates_the_request_parameters(json!({ "sort": "name" })).await
}

#[laravel::test]
async fn should_validate_the_request_parameters__dataset_pagination_must_be_an_array(
    _app: Application,
) -> laravel::Result<()> {
    validates_the_request_parameters(json!({ "pagination": "2" })).await
}

#[laravel::test]
async fn should_validate_the_request_parameters__dataset_export_must_be_a_boolean(
    _app: Application,
) -> laravel::Result<()> {
    validates_the_request_parameters(json!({ "export": "yes" })).await
}

#[laravel::test]
async fn should_validate_the_request_parameters__dataset_format_must_be_a_spreadsheet_type(
    _app: Application,
) -> laravel::Result<()> {
    validates_the_request_parameters(json!({ "export": "1", "format": "pdf" })).await
}

// ============================================================================
// Export
// ============================================================================

#[laravel::test]
async fn should_download_an_export_in_the_requested_format_instead_of_paginating(
    _app: Application,
) -> laravel::Result<()> {
    let batch = batch();

    create!(CartRule::factory() { description: batch.as_str(), name: "exported rule" }).await?;

    let mut grid = CartRuleFixtureDataGrid::data_grid(Some(&batch));

    let response = grid.process(json!({ "export": "1", "format": "xlsx" })).await?;

    let GridResponse::Download(download) = response else {
        panic!("the grid answered with its payload instead of a download");
    };

    assert!(grid.is_exportable());
    assert!(grid.export_file_name_with_extension().ends_with(".xlsx"));

    assert_eq!(download.file_name, grid.export_file_name_with_extension());
    assert_eq!(
        download.export.headings(),
        vec![
            "ID",
            "Name",
            "Action Type",
            "Discount",
            "Priority",
            "Status",
            "Starts From"
        ]
    );
    assert_eq!(
        download.export.query().pluck::<String>("name").await?,
        vec!["exported rule".to_owned()]
    );
    Ok(())
}

#[laravel::test]
async fn should_export_as_csv_when_no_format_is_requested(_app: Application) -> laravel::Result<()> {
    let batch = batch();

    fixture_rule(&batch).await?;

    let mut grid = CartRuleFixtureDataGrid::data_grid(Some(&batch));

    let response = grid.process(json!({ "export": "1" })).await?;

    let GridResponse::Download(download) = response else {
        panic!("the grid answered with its payload instead of a download");
    };

    assert!(grid.export_file_name_with_extension().ends_with(".csv"));

    assert_eq!(download.file_name, grid.export_file_name_with_extension());
    Ok(())
}

// ============================================================================
// Helper
// ============================================================================

#[laravel::test]
async fn should_resolve_a_datagrid_class_through_the_helper(_app: Application) -> laravel::Result<()> {
    data_grid::register(type_name::<CartRuleFixtureDataGrid>(), || {
        CartRuleFixtureDataGrid::data_grid(None)
    });

    let grid = data_grid::datagrid(type_name::<CartRuleFixtureDataGrid>())?;

    assert_eq!(grid.grid().class(), type_name::<CartRuleFixtureDataGrid>());
    Ok(())
}

#[laravel::test]
async fn should_reject_a_class_that_is_not_a_datagrid_in_the_helper(_app: Application) {
    let error = data_grid::datagrid(type_name::<CartRule>())
        .err()
        .expect("the class is rejected");

    assert!(error.is::<InvalidDataGrid>(), "unexpected error: {error}");
}

// ============================================================================
// Row Sanitization
// ============================================================================

/// A grid holding nothing of its own.
struct EmptyGrid;

impl Grid for EmptyGrid {
    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("cart_rules")
    }

    fn prepare_columns(&self, _grid: &mut GridState) -> laravel::Result<()> {
        Ok(())
    }
}

#[laravel::test]
async fn should_strip_the_tags_from_the_strings_a_row_holds_inside_arrays_as_well(_app: Application) {
    let _grid = DataGrid::new(EmptyGrid);

    let row = json!({
        "name": "<script>alert(1)</script>Rule",
        "options": ["<b>bold</b>", { "nested": "<i>deep</i>" }],
        "count": 7,
    });

    let sanitized = data_grid::sanitize_row(row.as_object().cloned().unwrap_or_default());

    assert_eq!(sanitized["name"], "alert(1)Rule");
    assert_eq!(sanitized["options"], json!(["bold", { "nested": "deep" }]));
    assert_eq!(sanitized["count"], 7);
}
