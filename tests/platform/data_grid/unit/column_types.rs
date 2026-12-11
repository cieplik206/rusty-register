//! Port of `DataGrid/tests/Unit/ColumnTypesTest.php`.
//!
//! PHP reads the nested `where` group a filter adds out of the builder's `wheres`. The Rust
//! builder keeps its clauses to itself, so each test compares the SQL and bindings of the filtered
//! query with those of the same query built with the clause PHP expects, as a nested group of
//! `or` clauses (a `having` group for an aggregate column). `likeOperator()` is the builder's
//! `like`, which is `ILIKE` on PostgreSQL.

use app::data_grid::{Column, ColumnDefinition, InvalidColumnExpression};
use app::models::cart_rule::CartRule;
use laravel::db::{self, Builder, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `Str::headline($index)`.
fn headline(index: &str) -> String {
    index
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolve a filterable column of the given type, optionally with a filter type.
fn filter_column(type_name: &str, index: &str, filterable_type: Option<&str>) -> laravel::Result<Column> {
    Column::resolve_type(ColumnDefinition::new(json!({
        "index": index,
        "label": headline(index),
        "type": type_name,
        "filterable": true,
        "filterable_type": filterable_type,
    })))
}

/// The SQL and bindings a query sends.
fn sql_of(query: &Builder) -> String {
    format!("{:?}", query.to_sql().expect("the query compiles"))
}

// ============================================================================
// Value Parsing
// ============================================================================

fn translates_an_integer_filter(filter: &str, expected: Builder) -> laravel::Result<()> {
    let query_builder =
        filter_column("integer", "sort_order", None)?.process_filter(db::table("cart_rules"), &json!(filter))?;

    assert_eq!(sql_of(&query_builder), sql_of(&expected));
    Ok(())
}

#[laravel::test]
async fn should_translate_an_integer_filter_into_the_matching_where_clause__dataset_equality(
    _app: Application,
) -> laravel::Result<()> {
    translates_an_integer_filter("5", db::table("cart_rules").filter(db::any([col("sort_order").eq(5)])))
}

#[laravel::test]
async fn should_translate_an_integer_filter_into_the_matching_where_clause__dataset_operator(
    _app: Application,
) -> laravel::Result<()> {
    translates_an_integer_filter(
        ">= 5",
        db::table("cart_rules").filter(db::any([col("sort_order").ge(5)])),
    )
}

#[laravel::test]
async fn should_translate_an_integer_filter_into_the_matching_where_clause__dataset_range(
    _app: Application,
) -> laravel::Result<()> {
    translates_an_integer_filter(
        "1 - 5",
        db::table("cart_rules").filter(db::any([col("sort_order").between(1, 5)])),
    )
}

#[laravel::test]
async fn should_translate_an_integer_filter_into_the_matching_where_clause__dataset_non_numeric(
    _app: Application,
) -> laravel::Result<()> {
    translates_an_integer_filter(
        "abc",
        db::table("cart_rules").filter(db::any([col("sort_order").eq(0)])),
    )
}

fn translates_a_decimal_filter(filter: &str, expected: Builder) -> laravel::Result<()> {
    let query_builder =
        filter_column("decimal", "discount_amount", None)?.process_filter(db::table("cart_rules"), &json!(filter))?;

    assert_eq!(sql_of(&query_builder), sql_of(&expected));
    Ok(())
}

#[laravel::test]
async fn should_translate_a_decimal_filter_into_the_matching_where_clause__dataset_equality(
    _app: Application,
) -> laravel::Result<()> {
    translates_a_decimal_filter(
        "2.25",
        db::table("cart_rules").filter(db::any([col("discount_amount").eq(2.25)])),
    )
}

#[laravel::test]
async fn should_translate_a_decimal_filter_into_the_matching_where_clause__dataset_operator(
    _app: Application,
) -> laravel::Result<()> {
    translates_a_decimal_filter(
        "> 1.5",
        db::table("cart_rules").filter(db::any([col("discount_amount").gt(1.5)])),
    )
}

#[laravel::test]
async fn should_translate_a_decimal_filter_into_the_matching_where_clause__dataset_range(
    _app: Application,
) -> laravel::Result<()> {
    translates_a_decimal_filter(
        "1.5 - 2.5",
        db::table("cart_rules").filter(db::any([col("discount_amount").between(1.5, 2.5)])),
    )
}

#[laravel::test]
async fn should_combine_several_text_values_with_a_like_clause_each(_app: Application) -> laravel::Result<()> {
    let column = filter_column("string", "name", None)?;

    let query_builder = column.process_filter(db::table("cart_rules"), &json!(["alpha", "beta"]))?;

    let expected = db::table("cart_rules").filter(db::any([col("name").like("%alpha%"), col("name").like("%beta%")]));

    assert_eq!(sql_of(&query_builder), sql_of(&expected));
    Ok(())
}

fn rejects_a_filter_value_that_is_neither_a_string_nor_an_array(
    type_name: &str,
    filterable_type: Option<&str>,
) -> laravel::Result<()> {
    let result = filter_column(type_name, "field", filterable_type)?.process_filter(db::table("cart_rules"), &json!(5));

    let error = result.expect_err("the filter value is rejected");
    assert!(error.is::<InvalidColumnExpression>(), "unexpected error: {error}");
    Ok(())
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_string(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("string", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_string_dropdown(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("string", Some("dropdown"))
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_integer(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("integer", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_decimal(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("decimal", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_boolean(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("boolean", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_date(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("date", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_datetime(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("datetime", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_aggregate(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("aggregate", None)
}

#[laravel::test]
async fn should_reject_a_filter_value_that_is_neither_a_string_nor_an_array__dataset_aggregate_dropdown(
    _app: Application,
) -> laravel::Result<()> {
    rejects_a_filter_value_that_is_neither_a_string_nor_an_array("aggregate", Some("dropdown"))
}

// ============================================================================
// Aggregate
// ============================================================================

#[laravel::test]
async fn should_filter_a_grouped_query_through_a_having_clause_on_an_aggregate_column(
    _app: Application,
) -> laravel::Result<()> {
    let pair = laravel::str::uuid().to_string();

    let single = laravel::str::uuid().to_string();

    for _ in 0..2 {
        create!(CartRule::factory() { description: pair.clone() }).await?;
    }

    create!(CartRule::factory() { description: single.clone() }).await?;

    let query_builder = db::table("cart_rules")
        .select((col("description"), col("*").count().alias("rule_count")))
        .filter(col("description").is_in([pair.clone(), single.clone()]))
        .group_by([col("description")]);

    let mut column = filter_column("aggregate", "rule_count", Some("dropdown"))?;

    column.set_column_name("COUNT(*)");

    let query_builder = column.process_filter(query_builder, &json!("2"))?;

    assert_eq!(query_builder.pluck::<String>("description").await?, vec![pair]);
    Ok(())
}

#[laravel::test]
async fn should_match_an_aggregate_text_filter_with_a_like_on_the_having_clause(
    _app: Application,
) -> laravel::Result<()> {
    let column = filter_column("aggregate", "rule_count", None)?;

    let query_builder = column.process_filter(db::table("cart_rules"), &Value::String("3".to_owned()))?;

    let expected = db::table("cart_rules").having(db::any([col("rule_count").like("%3%")]));

    assert_eq!(sql_of(&query_builder), sql_of(&expected));
    Ok(())
}
