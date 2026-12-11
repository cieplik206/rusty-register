//! `Webkul\Admin\DataGrids\Sales\RMA`: the admin grids of return requests and their settings.

pub mod custom_fields;
pub mod order_rma;
pub mod reasons;
pub mod requests;
pub mod rules;
pub mod statuses;

use laravel::db;
use serde_json::{Value, json};

use crate::data_grid::{ActionDefinition, Computed, MassActionDefinition, Row};
use crate::support::core::config::display;
use crate::support::core::grammar;
use crate::support::{php, routes, translator::trans};

/// `db_grammar()->concat($first, "' '", $last)`.
pub(crate) fn concat_name(first: &str, last: &str) -> String {
    grammar::concat(&[first, "' '", last])
}

/// `db_grammar()->groupConcat($column, $separator)`.
pub(crate) fn group_concat(column: &str, separator: &str) -> String {
    grammar::group_concat(column, separator, false, None)
}

/// `db_grammar()->dateDiff($g->now(), "order_items.created_at") <= order_items.rma_return_period`:
/// the ordered items whose return period has not run out, counted from the application clock in
/// the application timezone.
pub(crate) fn within_return_period() -> db::Raw {
    rusty_register_rma::return_period::within_return_period(&php::now(), &php::timezone())
}

/// `route($name, $row->{$key})`.
pub(crate) fn row_route(name: &str, row: &Row, key: &str) -> Value {
    let value = row.get(key).map(display).unwrap_or_default();

    json!(routes::url(name, vec![value.into()]).unwrap_or_default())
}

/// An action without an index linking to a named route with the row's id.
pub(crate) fn id_action(icon: &str, title_key: &str, method: &str, route: &'static str) -> ActionDefinition {
    ActionDefinition {
        index: None,
        icon: Some(json!(icon)),
        title: Some(Computed::Value(json!(trans(title_key, &[])))),
        method: Some(method.to_owned()),
        url: Some(Computed::closure(move |row| row_route(route, row, "id"))),
        condition: None,
    }
}

/// The `Enabled`/`Disabled` options of a status filter or mass update, labelled from `prefix`.
pub(crate) fn enabled_options(prefix: &str) -> Vec<Value> {
    vec![
        json!({ "label": trans(&format!("{prefix}.enabled"), &[]), "value": 1 }),
        json!({ "label": trans(&format!("{prefix}.disabled"), &[]), "value": 0 }),
    ]
}

/// The mass update of a grid's status column.
pub(crate) fn mass_update(prefix: &str, route: &str) -> MassActionDefinition {
    MassActionDefinition {
        icon: None,
        title: Some(trans(&format!("{prefix}.update"), &[])),
        method: Some("POST".to_owned()),
        url: Some(json!(routes::url(route, vec![]).unwrap_or_default())),
        options: Some(enabled_options(prefix)),
    }
}

/// The mass delete of a grid.
pub(crate) fn mass_delete(prefix: &str, route: &str) -> MassActionDefinition {
    MassActionDefinition {
        icon: None,
        title: Some(trans(&format!("{prefix}.delete"), &[])),
        method: Some("POST".to_owned()),
        url: Some(json!(routes::url(route, vec![]).unwrap_or_default())),
        options: None,
    }
}

/// The status column's badge: `<p class="label-active">Enabled</p>` or `label-canceled` for a
/// disabled row.
pub(crate) fn status_badge(prefix: &str, enabled: bool) -> Value {
    if enabled {
        json!(format!(
            "<p class=\"label-active\">{}</p>",
            trans(&format!("{prefix}.enabled"), &[])
        ))
    } else {
        json!(format!(
            "<p class=\"label-canceled\">{}</p>",
            trans(&format!("{prefix}.disabled"), &[])
        ))
    }
}

/// `if ($row->column)` of a tinyint column.
pub(crate) fn truthy(value: &Value) -> bool {
    crate::support::core::config::is_truthy(value)
}
