//! Port of `Webkul\Admin\CommandPalette`: everything the signed in admin may reach, for the admin
//! panel's command palette to search, from the admin menu (`NavigationProvider`), the system
//! configuration tree (`ConfigurationProvider`) and `config('command_palette')`
//! (`ActionProvider`, `RecordSources`, `Aliases`).

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::http::auth::admin::has_permission;
use crate::models::user::Admin;
use crate::support::core::config;
use crate::support::menu::{self, Menu, MenuItem};
use crate::support::routes::{self, Param};
use crate::support::translator::trans;

/// `Item::PATH_SEPARATOR`.
pub const PATH_SEPARATOR: &str = " › ";

const CATEGORY_PAGE: &str = "pages";
const CATEGORY_CONFIGURATION: &str = "configuration";
const CATEGORY_ACTION: &str = "actions";

/// `ConfigurationProvider::PERMISSION`, `ICON` and `NODE`.
const CONFIGURATION_PERMISSION: &str = "configuration";
const CONFIGURATION_ICON: &str = "icon-settings";
const CONFIGURATION_NODE: &str = "configuration";

/// Port of `Webkul\Admin\CommandPalette\Item`: one entry of the palette's tree.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub label: String,
    pub category: &'static str,
    pub url: Option<String>,
    pub path: Option<String>,
    pub icon: Option<String>,
    pub keywords: Vec<String>,
    pub children: Vec<Item>,
    pub key: Option<String>,
    pub parent: Option<String>,
    pub source: Option<String>,
}

impl Item {
    /// `type()`: how the palette treats the entry.
    pub fn r#type(&self) -> &'static str {
        if self.source.is_some() {
            return "collection";
        }

        if self.children.is_empty() {
            return "navigate";
        }

        if self.category != CATEGORY_CONFIGURATION || self.leads_beyond() {
            "branch"
        } else {
            "navigate"
        }
    }

    /// `toArray()`.
    pub fn to_json(&self) -> Value {
        let mut keywords: Vec<&str> = Vec::new();

        for keyword in &self.keywords {
            if !keyword.is_empty() && keyword != "0" && !keywords.contains(&keyword.as_str()) {
                keywords.push(keyword);
            }
        }

        json!({
            "label": self.label,
            "url": self.url,
            "category": self.category,
            "type": self.r#type(),
            "path": self.path,
            "icon": self.icon,
            "source": self.source,
            "keywords": keywords,
            "children": self.children.iter().map(Item::to_json).collect::<Vec<_>>(),
        })
    }

    /// `leadsBeyond()`: whether a child goes anywhere this entry does not.
    fn leads_beyond(&self) -> bool {
        self.children
            .iter()
            .any(|child| child.source.is_some() || child.url != self.url || child.leads_beyond())
    }
}

/// `CommandPalette::items()`: the providers' entries as one tree, with each record source's
/// collection and each entry naming a parent grafted under that parent.
pub fn items(admin: Option<&Admin>) -> laravel::Result<Vec<Value>> {
    let mut roots = Vec::new();
    let mut orphans = Vec::new();

    for item in navigation_items()?
        .into_iter()
        .chain(configuration_items(admin))
        .chain(action_items(admin))
    {
        if item.parent.is_some() {
            orphans.push(item);
        } else {
            roots.push(item);
        }
    }

    let mut index = HashMap::new();
    index_by_key(&roots, &mut Vec::new(), &mut index);

    for source in record_sources(admin) {
        let node = source["node"].as_str().map(str::to_owned);
        graft(
            &mut roots,
            &index,
            node.as_deref(),
            collection_for(&source),
            &mut orphans,
        );
    }

    let mut fallback = Vec::new();

    for orphan in orphans {
        let parent = orphan.parent.clone();
        graft(&mut roots, &index, parent.as_deref(), orphan, &mut fallback);
    }

    roots.extend(fallback);

    Ok(roots.iter().map(Item::to_json).collect())
}

/// `collectionFor($source)`: the entry that opens every record of a source.
fn collection_for(source: &Value) -> Item {
    let key = source["key"].as_str().unwrap_or_default().to_owned();

    Item {
        label: source["collection_title"].as_str().unwrap_or_default().to_owned(),
        category: CATEGORY_PAGE,
        url: source["index"].as_str().map(str::to_owned),
        icon: source["icon"].as_str().map(str::to_owned),
        keywords: vec!["all".to_owned(), key.clone()],
        source: Some(key),
        ..Item::default()
    }
}

/// `graft($index, $key, $item, $fallback)`: the item under the indexed entry of the key, with the
/// trail to it as its path unless it has one, or onto the fallback.
fn graft(
    roots: &mut [Item],
    index: &HashMap<String, Vec<usize>>,
    key: Option<&str>,
    mut item: Item,
    fallback: &mut Vec<Item>,
) {
    let Some(position) = key.filter(|key| !key.is_empty()).and_then(|key| index.get(key)) else {
        fallback.push(item);
        return;
    };

    let parent = entry_at(roots, position);

    if item.path.is_none() {
        item.path = Some(match &parent.path {
            Some(path) if !path.is_empty() => format!("{path}{PATH_SEPARATOR}{}", parent.label),
            _ => parent.label.clone(),
        });
    }

    parent.children.push(item);
}

fn entry_at<'a>(roots: &'a mut [Item], position: &[usize]) -> &'a mut Item {
    let (first, rest) = position.split_first().expect("an indexed entry has a position");

    rest.iter()
        .fold(&mut roots[*first], |item, index| &mut item.children[*index])
}

/// `indexByKey($items)`: where each keyed entry sits, the first entry of a key winning.
fn index_by_key(items: &[Item], trail: &mut Vec<usize>, index: &mut HashMap<String, Vec<usize>>) {
    for (position, item) in items.iter().enumerate() {
        trail.push(position);

        if let Some(key) = item.key.as_ref().filter(|key| !key.is_empty()) {
            index.entry(key.clone()).or_insert_with(|| trail.clone());
        }

        index_by_key(&item.children, trail, index);

        trail.pop();
    }
}

/// `Aliases::for($key)`: the extra terms `config('command_palette.aliases')` gives a key.
fn aliases_for(key: &str) -> Vec<String> {
    if key.is_empty() {
        return Vec::new();
    }

    config::get("command_palette.aliases")
        .and_then(|aliases| aliases.get(key))
        .and_then(Value::as_array)
        .map(|terms| terms.iter().map(text).collect())
        .unwrap_or_default()
}

/// The segments of a dotted key, read with spaces for underscores, then the key's aliases.
fn keywords(key: &str) -> Vec<String> {
    key.split('.')
        .map(|segment| segment.replace('_', " "))
        .chain(aliases_for(key))
        .collect()
}

/// `NavigationProvider::items()`: the admin menu.
fn navigation_items() -> laravel::Result<Vec<Item>> {
    Ok(walk_menu(&Menu::new().items(menu::ADMIN)?, &[]))
}

fn walk_menu(menu_items: &[MenuItem], trail: &[String]) -> Vec<Item> {
    menu_items
        .iter()
        .map(|menu_item| {
            let mut child_trail = trail.to_vec();
            child_trail.push(menu_item.name.clone());

            Item {
                label: menu_item.name.clone(),
                category: CATEGORY_PAGE,
                url: Some(menu_item.url()),
                path: (!trail.is_empty()).then(|| trail.join(PATH_SEPARATOR)),
                icon: Some(menu_item.icon.clone()).filter(|icon| !icon.is_empty()),
                keywords: keywords(&menu_item.key),
                children: walk_menu(&menu_item.children, &child_trail),
                key: Some(menu_item.key.clone()),
                ..Item::default()
            }
        })
        .collect()
}

/// A node of the system configuration tree, as `system_config()->getItems()` builds it from
/// `config('core')`: an item, or one of an item's fields.
enum ConfigEntry {
    Item {
        key: String,
        name: String,
        children: Vec<ConfigEntry>,
        fields: Vec<Value>,
    },
    Field {
        name: String,
        title: String,
    },
}

/// `ConfigurationProvider::items()`: the system configuration tree, for an admin who may change
/// the configuration.
fn configuration_items(admin: Option<&Admin>) -> Vec<Item> {
    if !has_permission(admin, CONFIGURATION_PERMISSION) {
        return Vec::new();
    }

    walk_configuration(configuration_tree(), &[], None, 0)
}

fn walk_configuration(entries: Vec<ConfigEntry>, trail: &[String], page_key: Option<&str>, depth: usize) -> Vec<Item> {
    let mut items = Vec::new();

    for entry in entries {
        let (name, key, keyword_key, descendants) = match entry {
            ConfigEntry::Item {
                key,
                name,
                children,
                fields,
            } => {
                let descendants = if children.is_empty() {
                    fields
                        .iter()
                        .map(|field| ConfigEntry::Field {
                            name: text(&field["name"]),
                            title: text(&field["title"]),
                        })
                        .collect()
                } else {
                    children
                };

                (name, Some(key.clone()), key, descendants)
            }
            ConfigEntry::Field { name, title } => (trans(&title, &[]), None, name, Vec::new()),
        };

        if name.is_empty() {
            continue;
        }

        let target = match (depth >= 2, page_key, &key) {
            (true, Some(page_key), _) => page_key.to_owned(),
            (_, _, Some(key)) => key.clone(),
            _ => String::new(),
        };

        let mut child_trail = trail.to_vec();
        child_trail.push(name.clone());

        let path = std::iter::once(trans("admin::app.configuration.index.title", &[]))
            .chain(trail.iter().cloned())
            .collect::<Vec<_>>()
            .join(PATH_SEPARATOR);

        items.push(Item {
            url: routes::url("admin.configuration.index", vec![target.replace('.', "/").into()]).ok(),
            children: walk_configuration(descendants, &child_trail, Some(&target), depth + 1),
            label: name,
            category: CATEGORY_CONFIGURATION,
            path: Some(path),
            icon: Some(CONFIGURATION_ICON.to_owned()),
            keywords: keywords(&keyword_key),
            key,
            parent: (depth == 0).then(|| CONFIGURATION_NODE.to_owned()),
            ..Item::default()
        });
    }

    items
}

/// `SystemConfig::prepareConfigurationItems()`: `config('core')` nested by its dotted keys, each
/// level sorted by `sort`.
fn configuration_tree() -> Vec<ConfigEntry> {
    let mut nested = Map::new();

    for item in config::get("core").and_then(Value::as_array).into_iter().flatten() {
        insert_dotted(&mut nested, item["key"].as_str().unwrap_or_default(), item);
    }

    let mut roots: Vec<&Value> = nested.values().collect();
    roots.sort_by(|a, b| sort_of(a).total_cmp(&sort_of(b)));

    roots.into_iter().map(config_entry).collect()
}

fn config_entry(item: &Value) -> ConfigEntry {
    let mut children: Vec<&Value> = item
        .as_object()
        .into_iter()
        .flat_map(Map::values)
        .filter(|value| value.is_object() && !value["name"].is_null())
        .collect();
    children.sort_by(|a, b| sort_of(a).total_cmp(&sort_of(b)));

    ConfigEntry::Item {
        key: text(&item["key"]),
        name: trans(&text(&item["name"]), &[]),
        children: children.into_iter().map(config_entry).collect(),
        fields: item["fields"].as_array().cloned().unwrap_or_default(),
    }
}

/// `collect()->sortBy('sort')`, which reads a missing sort as `null`, before every number.
fn sort_of(item: &Value) -> f64 {
    match &item["sort"] {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        _ => f64::NEG_INFINITY,
    }
}

/// `Arr::undot(Arr::dot(..))` of an item stored under its dotted key.
fn insert_dotted(nested: &mut Map<String, Value>, key: &str, item: &Value) {
    let mut target = nested;
    let mut segments = key.split('.').peekable();

    while let Some(segment) = segments.next() {
        let entry = target
            .entry(segment.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));

        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }

        let map = entry.as_object_mut().expect("the entry is an object");

        if segments.peek().is_none() {
            if let Value::Object(fields) = item {
                for (field, value) in fields {
                    map.insert(field.clone(), value.clone());
                }
            }

            return;
        }

        target = map;
    }
}

/// `ActionProvider::items()`: the actions of `config('command_palette.actions')` the admin may
/// start whose route exists.
fn action_items(admin: Option<&Admin>) -> Vec<Item> {
    let mut items = Vec::new();

    for action in config::get("command_palette.actions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !permitted(admin, action) {
            continue;
        }

        let Some(url) = route_for(action["route"].as_str(), route_params(&action["params"])) else {
            continue;
        };

        items.push(Item {
            label: trans(&text(&action["title"]), &[]),
            category: CATEGORY_ACTION,
            url: Some(url),
            path: action["path"].as_str().map(|path| trans(path, &[])),
            icon: action["icon"].as_str().map(str::to_owned),
            keywords: action["keywords"].as_array().into_iter().flatten().map(text).collect(),
            parent: action["parent"].as_str().map(str::to_owned),
            ..Item::default()
        });
    }

    items
}

/// `RecordSources::all()`: the record sources of `config('command_palette.records')` the admin may
/// search whose endpoint exists.
pub fn record_sources(admin: Option<&Admin>) -> Vec<Value> {
    let mut sources = Vec::new();

    for source in config::get("command_palette.records")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !permitted(admin, source) {
            continue;
        }

        let Some(endpoint) = route_for(source["endpoint"].as_str(), Vec::new()) else {
            continue;
        };

        let title = trans(&text(&source["title"]), &[]);

        sources.push(json!({
            "key": source["key"],
            "node": source["node"],
            "title": title,
            "collection_title": trans("admin::app.command-palette.all", &[("resource", title.as_str())]),
            "endpoint": endpoint,
            "index": route_for(source["index"].as_str(), Vec::new()),
            "link": route_for(source["link"].as_str(), vec![":id".into()]),
            "label": match &source["label"] {
                Value::Null => json!(["name"]),
                label => label.clone(),
            },
            "prefix": match &source["prefix"] {
                Value::Null => json!(""),
                prefix => prefix.clone(),
            },
            "meta": source["meta"],
            "icon": source["icon"],
            "actions": record_actions(admin, source),
        }));
    }

    sources
}

/// `RecordSources::actionsFor($source)`.
fn record_actions(admin: Option<&Admin>, source: &Value) -> Vec<Value> {
    let mut actions = Vec::new();

    for action in source["actions"].as_array().into_iter().flatten() {
        if !permitted(admin, action) {
            continue;
        }

        let Some(link) = route_for(action["route"].as_str(), vec![":id".into()]) else {
            continue;
        };

        actions.push(json!({
            "title": trans(&text(&action["title"]), &[]),
            "link": link,
            "icon": action["icon"],
        }));
    }

    actions
}

/// An entry without a `permission`, or one whose permission the admin holds.
fn permitted(admin: Option<&Admin>, entry: &Value) -> bool {
    let permission = text(&entry["permission"]);

    permission.is_empty() || permission == "0" || has_permission(admin, &permission)
}

/// `route($name, $params)`, or `None` when there is no name or the route cannot be built.
fn route_for(name: Option<&str>, params: Vec<Param>) -> Option<String> {
    let name = name.filter(|name| !name.is_empty())?;

    routes::url(name, params).ok()
}

/// An entry's `params`, positional or named.
fn route_params(params: &Value) -> Vec<Param> {
    match params {
        Value::Array(values) => values.iter().map(|value| text(value).into()).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| Param::Named(key.clone(), text(value)))
            .collect(),
        _ => Vec::new(),
    }
}

/// The cache key an admin's index is held under: their role's permissions and the locale.
pub fn cache_key(admin: Option<&Admin>) -> String {
    use md5::{Digest, Md5};

    let role = admin.and_then(|admin| admin.role.try_loaded());
    let encoded = json!([
        role.map(|role| role.permission_type),
        role.and_then(|role| role.permissions.clone()),
    ])
    .to_string();

    format!(
        "command_palette.{}.{}",
        hex::encode(Md5::digest(encoded.as_bytes())),
        crate::support::translator::locale()
    )
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        Value::Bool(flag) => if *flag { "1" } else { "" }.to_owned(),
        other => other.to_string(),
    }
}
