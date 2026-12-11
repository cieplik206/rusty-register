//! `Webkul\Admin\DataGrids`: the admin panel's grids.

pub mod catalog;
pub mod cms;
pub mod customers;
pub mod marketing;
pub mod rma;
pub mod sales;
pub mod settings;

use serde_json::json;

use crate::data_grid::{ActionDefinition, Computed, MassActionDefinition};
use crate::support::core::config::display;
use crate::support::{routes, translator};

/// `addAction([...])` of a row action linking to a named route with the row's `key` column.
pub fn route_action(
    index: &str,
    icon: &str,
    title_key: &str,
    method: &str,
    route: &'static str,
    key: &'static str,
) -> ActionDefinition {
    ActionDefinition {
        index: Some(index.to_owned()),
        icon: Some(json!(icon)),
        title: Some(Computed::Value(json!(translator::trans(title_key, &[])))),
        method: Some(method.to_owned()),
        url: Some(Computed::closure(move |row| {
            json!(routes::url(route, vec![display(&row[key]).into()]).unwrap_or_default())
        })),
        condition: None,
    }
}

/// `addMassAction([...])` posting to a named route.
pub fn mass_action(icon: &str, title_key: &str, method: &str, route: &str) -> MassActionDefinition {
    MassActionDefinition {
        icon: Some(icon.to_owned()),
        title: Some(translator::trans(title_key, &[])),
        method: Some(method.to_owned()),
        url: Some(json!(routes::url(route, vec![]).unwrap_or_default())),
        options: None,
    }
}
