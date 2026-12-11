//! Port of `DataGrid/tests/Unit/ColumnTest.php`.
//!
//! A column array is a `ColumnDefinition` (its plain keys as JSON, its closures beside them), and
//! the column class a type resolves to is the column's `ColumnType`. `toThrow(Exception::class,
//! $message)` checks the error's type and that its message contains the given one.

use std::sync::Arc;

use app::data_grid::column::RowClosure;
use app::data_grid::{
    Column, ColumnDefinition, ColumnType, DateRangeOption, FilterType, InvalidColumn, InvalidColumnType,
};
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `expect(fn () => ...)->toThrow(E::class, $message)`.
fn assert_throws<E: std::error::Error + Send + Sync + 'static>(result: laravel::Result<Column>, message: Option<&str>) {
    let error = result.expect_err("the column is rejected");

    assert!(error.is::<E>(), "unexpected error: {error}");
    if let Some(message) = message {
        assert!(
            error.to_string().contains(message),
            "{error} does not contain {message}"
        );
    }
}

// ============================================================================
// Type Resolution
// ============================================================================

fn resolves_the_column_type(type_name: &str, class: ColumnType) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(
        json!({ "index": "field", "label": "Field", "type": type_name }),
    ))?;

    assert_eq!(ColumnType::class_name(type_name)?, class);
    assert_eq!(column.column_type(), class);
    assert_eq!(column.type_name(), type_name);
    Ok(())
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_string(_app: Application) -> laravel::Result<()> {
    resolves_the_column_type("string", ColumnType::Text)
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_integer(
    _app: Application,
) -> laravel::Result<()> {
    resolves_the_column_type("integer", ColumnType::Integer)
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_decimal(
    _app: Application,
) -> laravel::Result<()> {
    resolves_the_column_type("decimal", ColumnType::Decimal)
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_boolean(
    _app: Application,
) -> laravel::Result<()> {
    resolves_the_column_type("boolean", ColumnType::Boolean)
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_date(_app: Application) -> laravel::Result<()> {
    resolves_the_column_type("date", ColumnType::Date)
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_datetime(
    _app: Application,
) -> laravel::Result<()> {
    resolves_the_column_type("datetime", ColumnType::Datetime)
}

#[laravel::test]
async fn should_resolve_each_column_type_to_its_column_class__dataset_aggregate(
    _app: Application,
) -> laravel::Result<()> {
    resolves_the_column_type("aggregate", ColumnType::Aggregate)
}

#[laravel::test]
async fn should_reject_an_unknown_column_type(_app: Application) {
    assert_throws::<InvalidColumnType>(
        Column::resolve_type(ColumnDefinition::new(
            json!({ "index": "field", "label": "Field", "type": "uuid" }),
        )),
        Some("Invalid column type: uuid"),
    );
}

fn requires_the_key(column: Value, missing_key: &str) {
    assert_throws::<InvalidColumn>(
        Column::resolve_type(ColumnDefinition::new(column)),
        Some(&format!("The `{missing_key}` key is required.")),
    );
}

#[laravel::test]
async fn should_require_the_index_label_and_type_keys__dataset_index(_app: Application) {
    requires_the_key(json!({ "label": "Field", "type": "string" }), "index");
}

#[laravel::test]
async fn should_require_the_index_label_and_type_keys__dataset_label(_app: Application) {
    requires_the_key(json!({ "index": "field", "type": "string" }), "label");
}

#[laravel::test]
async fn should_require_the_index_label_and_type_keys__dataset_type(_app: Application) {
    requires_the_key(json!({ "index": "field", "label": "Field" }), "type");
}

// ============================================================================
// Flags
// ============================================================================

#[laravel::test]
async fn should_apply_the_column_defaults_and_expose_them_through_to_array(_app: Application) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(
        json!({ "index": "name", "label": "Name", "type": "string" }),
    ))?;

    assert_eq!(
        column.to_array(),
        json!({
            "index": "name",
            "label": "Name",
            "type": "string",
            "searchable": false,
            "filterable": false,
            "filterable_type": null,
            "filterable_options": [],
            "allow_multiple_values": true,
            "sortable": false,
            "exportable": true,
            "visibility": true,
        })
    );
    assert_eq!(column.column_name(), "name");
    assert!(column.closure().is_none());
    Ok(())
}

#[laravel::test]
async fn should_honour_the_flags_a_column_is_declared_with(_app: Application) -> laravel::Result<()> {
    let closure: RowClosure = Arc::new(|row| json!(row["name"].as_str().unwrap_or_default().to_uppercase()));

    let mut definition = ColumnDefinition::new(json!({
        "index": "name",
        "label": "Name",
        "type": "string",
        "searchable": true,
        "filterable": true,
        "filterable_type": "dropdown",
        "filterable_options": [{ "label": "Alpha", "value": "alpha" }],
        "allow_multiple_values": false,
        "sortable": true,
        "exportable": false,
        "visibility": false,
    }));
    definition.closure = Some(Arc::clone(&closure));

    let column = Column::resolve_type(definition)?;

    assert_eq!(
        column.to_array(),
        json!({
            "index": "name",
            "label": "Name",
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": [{ "label": "Alpha", "value": "alpha" }],
            "allow_multiple_values": false,
            "sortable": true,
            "exportable": false,
            "visibility": false,
        })
    );
    assert!(
        column
            .closure()
            .is_some_and(|column_closure| Arc::ptr_eq(column_closure, &closure))
    );
    Ok(())
}

#[laravel::test]
async fn should_resolve_filterable_options_given_as_a_closure(_app: Application) -> laravel::Result<()> {
    let column = Column::resolve_type(
        ColumnDefinition::new(json!({
            "index": "group",
            "label": "Group",
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
        }))
        .filterable_options_using(|| vec![json!({ "label": "General", "value": 1 })]),
    )?;

    assert_eq!(column.filterable_options(), [json!({ "label": "General", "value": 1 })]);
    Ok(())
}

#[laravel::test]
async fn should_map_the_index_onto_another_query_column_without_renaming_the_index(
    _app: Application,
) -> laravel::Result<()> {
    let mut column = Column::resolve_type(ColumnDefinition::new(
        json!({ "index": "name", "label": "Name", "type": "string" }),
    ))?;

    column.set_column_name("customers.name");

    assert_eq!(column.index(), "name");
    assert_eq!(column.column_name(), "customers.name");
    Ok(())
}

// ============================================================================
// Type Specific Rules
// ============================================================================

#[laravel::test]
async fn should_default_a_boolean_column_to_a_dropdown_with_true_and_false_options(
    _app: Application,
) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(
        json!({ "index": "status", "label": "Status", "type": "boolean", "filterable": true }),
    ))?;

    assert_eq!(column.filterable_type(), Some(FilterType::Dropdown.value()));
    assert_eq!(
        column.filterable_options(),
        [
            json!({ "label": trans("admin::app.components.datagrid.filters.boolean-options.true", &[]), "value": 1 }),
            json!({ "label": trans("admin::app.components.datagrid.filters.boolean-options.false", &[]), "value": 0 }),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn should_keep_the_options_a_boolean_column_is_declared_with(_app: Application) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(json!({
        "index": "status",
        "label": "Status",
        "type": "boolean",
        "filterable": true,
        "filterable_options": [{ "label": "Enabled", "value": 1 }],
    })))?;

    assert_eq!(column.filterable_options(), [json!({ "label": "Enabled", "value": 1 })]);
    Ok(())
}

#[laravel::test]
async fn should_reject_a_boolean_column_whose_filter_is_not_a_dropdown(_app: Application) {
    assert_throws::<InvalidColumn>(
        Column::resolve_type(ColumnDefinition::new(json!({
            "index": "status",
            "label": "Status",
            "type": "boolean",
            "filterable_type": "date_range",
        }))),
        Some("Boolean filters will only work with `dropdown` type."),
    );
}

fn accepts_only_the_matching_range_filter(type_name: &str, accepted: &str, rejected: &str) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(json!({
        "index": "created_at",
        "label": "Created",
        "type": type_name,
        "filterable_type": accepted,
    })))?;

    assert_eq!(column.filterable_type(), Some(accepted));
    assert_throws::<InvalidColumn>(
        Column::resolve_type(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": "Created",
            "type": type_name,
            "filterable_type": rejected,
        }))),
        None,
    );
    Ok(())
}

#[laravel::test]
async fn should_only_accept_the_matching_range_filter_on_date_and_datetime_columns__dataset_date(
    _app: Application,
) -> laravel::Result<()> {
    accepts_only_the_matching_range_filter("date", "date_range", "datetime_range")
}

#[laravel::test]
async fn should_only_accept_the_matching_range_filter_on_date_and_datetime_columns__dataset_datetime(
    _app: Application,
) -> laravel::Result<()> {
    accepts_only_the_matching_range_filter("datetime", "datetime_range", "dropdown")
}

fn defaults_to_the_named_date_range_options(type_name: &str) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(json!({
        "index": "created_at",
        "label": "Created",
        "type": type_name,
        "filterable": true,
    })))?;

    let names: Vec<Value> = column
        .filterable_options()
        .iter()
        .map(|option| option["name"].clone())
        .collect();
    let expected: Vec<Value> = DateRangeOption::ALL
        .iter()
        .map(|option| json!(option.value()))
        .collect();

    assert_eq!(names, expected);

    let first = column.filterable_options()[0]
        .as_object()
        .expect("an option is an array");
    for key in ["name", "label", "from", "to"] {
        assert!(first.contains_key(key), "the option has no `{key}`");
    }
    Ok(())
}

#[laravel::test]
async fn should_default_date_and_datetime_columns_to_the_named_date_range_options__date(
    _app: Application,
) -> laravel::Result<()> {
    defaults_to_the_named_date_range_options("date")
}

#[laravel::test]
async fn should_default_date_and_datetime_columns_to_the_named_date_range_options__datetime(
    _app: Application,
) -> laravel::Result<()> {
    defaults_to_the_named_date_range_options("datetime")
}

fn never_allows_multiple_values(type_name: &str) -> laravel::Result<()> {
    let column = Column::resolve_type(ColumnDefinition::new(json!({
        "index": "qty",
        "label": "Qty",
        "type": type_name,
        "allow_multiple_values": true,
    })))?;

    assert!(!column.allow_multiple_values());
    Ok(())
}

#[laravel::test]
async fn should_never_allow_multiple_values_on_integer_and_decimal_columns__integer(
    _app: Application,
) -> laravel::Result<()> {
    never_allows_multiple_values("integer")
}

#[laravel::test]
async fn should_never_allow_multiple_values_on_integer_and_decimal_columns__decimal(
    _app: Application,
) -> laravel::Result<()> {
    never_allows_multiple_values("decimal")
}
