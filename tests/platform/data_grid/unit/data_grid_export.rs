//! Port of `DataGrid/tests/Unit/DataGridExportTest.php`.

use app::data_grid::{DataGridExport, Row};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::data_grid::fixtures::CartRuleFixtureDataGrid;

/// A raw grid row with every fixture column, overridden by the given values.
fn fixture_record(overrides: Value) -> Row {
    let mut record = json!({
        "rule_id": 1,
        "name": "Rule",
        "action_type": "by_percent",
        "discount_amount": "10.0000",
        "sort_order": 1,
        "status": 1,
        "starts_from": null,
        "created_at": "2024-02-01 00:00:00",
    });

    if let (Some(record), Value::Object(overrides)) = (record.as_object_mut(), overrides) {
        record.extend(overrides);
    }

    match record {
        Value::Object(record) => record,
        _ => Row::new(),
    }
}

/// `beforeEach`: the fixture grid's exporter, once its columns are prepared.
fn export() -> laravel::Result<DataGridExport> {
    let mut grid = CartRuleFixtureDataGrid::data_grid(None);

    grid.prepare_columns()?;

    Ok(grid.exporter())
}

// ============================================================================
// Headings And Mapping
// ============================================================================

#[laravel::test]
async fn should_build_the_headings_from_the_exportable_columns_only(_app: Application) -> laravel::Result<()> {
    let export = export()?;

    assert_eq!(
        export.headings(),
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
    Ok(())
}

#[laravel::test]
async fn should_map_a_record_onto_the_exportable_column_values(_app: Application) -> laravel::Result<()> {
    let export = export()?;

    let record = fixture_record(json!({ "rule_id": 7, "name": "Spring sale", "starts_from": "2024-03-01 00:00:00" }));

    assert_eq!(
        export.map(&record),
        vec![
            json!(7),
            json!("Spring sale"),
            json!("by_percent"),
            json!("10.0000"),
            json!(1),
            json!(1),
            json!("2024-03-01 00:00:00"),
        ]
    );
    Ok(())
}

// ============================================================================
// Formula Injection
// ============================================================================

fn neutralises_a_formula(value: &str) -> laravel::Result<()> {
    let export = export()?;

    assert_eq!(
        export.map(&fixture_record(json!({ "name": value })))[1],
        json!(format!("'{value}"))
    );
    Ok(())
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_equals(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("=SUM(A1:A2)")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_plus(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("+1")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_minus(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("-1")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_at(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("@cmd")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_pipe(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("|cmd")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_percent(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("%x")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_leading_tab(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("\t=x")
}

#[laravel::test]
async fn should_neutralise_a_value_a_spreadsheet_would_evaluate_as_a_formula__dataset_leading_spaces(
    _app: Application,
) -> laravel::Result<()> {
    neutralises_a_formula("  =x")
}

fn leaves_a_harmless_value_untouched(value: Value) -> laravel::Result<()> {
    let export = export()?;

    assert_eq!(export.map(&fixture_record(json!({ "name": value.clone() })))[1], value);
    Ok(())
}

#[laravel::test]
async fn should_leave_harmless_values_untouched__dataset_plain_text(_app: Application) -> laravel::Result<()> {
    leaves_a_harmless_value_untouched(json!("Spring sale"))
}

#[laravel::test]
async fn should_leave_harmless_values_untouched__dataset_dash_inside(_app: Application) -> laravel::Result<()> {
    leaves_a_harmless_value_untouched(json!("spring-sale"))
}

#[laravel::test]
async fn should_leave_harmless_values_untouched__dataset_empty(_app: Application) -> laravel::Result<()> {
    leaves_a_harmless_value_untouched(json!(""))
}

#[laravel::test]
async fn should_leave_harmless_values_untouched__dataset_blank(_app: Application) -> laravel::Result<()> {
    leaves_a_harmless_value_untouched(json!("   "))
}

#[laravel::test]
async fn should_leave_harmless_values_untouched__dataset_integer(_app: Application) -> laravel::Result<()> {
    leaves_a_harmless_value_untouched(json!(7))
}

#[laravel::test]
async fn should_leave_harmless_values_untouched__dataset_null(_app: Application) -> laravel::Result<()> {
    leaves_a_harmless_value_untouched(Value::Null)
}
