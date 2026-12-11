//! `Webkul\Admin\DataGrids\Marketing`.

pub mod communications;
pub mod promotions;
pub mod search_seo;

use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ActionDefinition, MassActionDefinition};
use crate::support::core;
use crate::support::translator::trans;

/// `addMassAction(['title' => trans($titleKey), 'method' => 'POST', 'url' => route($route)])`.
pub fn mass_action(title_key: &str, method: &str, route: &str) -> MassActionDefinition {
    MassActionDefinition {
        icon: None,
        title: Some(trans(title_key, &[])),
        method: Some(method.to_owned()),
        url: Some(json!(
            crate::support::routes::url(route, Vec::new()).unwrap_or_default()
        )),
        options: None,
    }
}

/// `core()->getAllChannels()->map(fn ($channel) => ['label' => $channel->name, 'value' => $channel->id])`.
pub fn channel_options() -> Vec<Value> {
    let core = core::current();

    core.all_channels()
        .iter()
        .map(|channel| json!({ "label": core.channel_name(channel), "value": channel.id }))
        .collect()
}

/// `core()->getAllLocales()->map(fn ($locale) => ['label' => $locale->name, 'value' => $locale->code])`.
pub fn locale_options() -> Vec<Value> {
    core::current()
        .all_locales()
        .iter()
        .map(|locale| json!({ "label": locale.name, "value": locale.code }))
        .collect()
}

/// `addAction([...])` of an action PHP declares without an `index`.
pub fn unnamed_action(
    icon: &str,
    title_key: &str,
    method: &str,
    route: &'static str,
    key: &'static str,
) -> ActionDefinition {
    let mut action = route_action("", icon, title_key, method, route, key);
    action.index = None;
    action
}
