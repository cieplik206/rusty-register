//! Port of `Core/tests/Unit/ConfigurationConventionsTest.php`.
//!
//! `config('core')` is read from its dump, `resources/data/config/core.json`.

use std::collections::BTreeMap;

use app::support::core::config;
use laravel::testing::prelude::*;
use serde_json::Value;

/// `config('core')`'s items.
fn core_items() -> &'static [Value] {
    config::get("core")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// The fields an item declares (`$item['fields'] ?? []`).
fn fields_of(item: &Value) -> &[Value] {
    item.get("fields")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// Every depend condition a configuration field declares, as code => condition.
fn configuration_depends() -> BTreeMap<String, String> {
    let mut depends = BTreeMap::new();

    for item in core_items() {
        for field in fields_of(item) {
            let condition = match field.get("depends") {
                None | Some(Value::Null) => continue,
                Some(Value::String(condition)) if condition.is_empty() || condition == "0" => continue,
                Some(Value::String(condition)) => condition.clone(),
                Some(other) => config::display(other),
            };

            depends.insert(
                format!("{}.{}", config::display(&item["key"]), config::display(&field["name"])),
                condition,
            );
        }
    }

    depends
}

// ============================================================================
// Depend Conditions
// ============================================================================

#[laravel::test]
async fn should_name_the_field_a_depend_condition_reads_and_the_value_it_expects(_app: Application) {
    let malformed: BTreeMap<_, _> = configuration_depends()
        .into_iter()
        .filter(|(_, condition)| !condition.contains(':'))
        .collect();

    assert!(malformed.is_empty(), "{malformed:?}");
}

#[laravel::test]
async fn should_write_every_boolean_depend_condition_as_0_or_1_never_as_true_or_false(_app: Application) {
    let spelled: BTreeMap<_, _> = configuration_depends()
        .into_iter()
        .filter(|(_, condition)| {
            let expected = condition.split_once(':').map_or("", |(_, expected)| expected);

            expected.split(',').any(|value| value == "true" || value == "false")
        })
        .collect();

    assert!(spelled.is_empty(), "{spelled:?}");
}

// ============================================================================
// Boolean Defaults
// ============================================================================

#[laravel::test]
async fn should_default_every_boolean_field_to_the_integer_0_or_1(_app: Application) {
    let mut wrong = BTreeMap::new();

    for item in core_items() {
        for field in fields_of(item) {
            if field.get("type").and_then(Value::as_str) != Some("boolean") {
                continue;
            }
            let Some(default) = field.get("default") else {
                continue;
            };

            let is_integer_zero_or_one = default.as_i64().is_some_and(|default| default == 0 || default == 1)
                && (default.is_i64() || default.is_u64());

            if !is_integer_zero_or_one {
                wrong.insert(
                    format!("{}.{}", config::display(&item["key"]), config::display(&field["name"])),
                    default.clone(),
                );
            }
        }
    }

    assert!(wrong.is_empty(), "{wrong:?}");
}
