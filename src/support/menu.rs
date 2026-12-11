//! Port of `Webkul\Core\Menu` and `Webkul\Core\Menu\MenuItem`: the admin and customer menus built
//! from `config('menu.<area>')`.

use serde_json::{Map, Value};

use crate::http::auth::admin::has_permission;
use crate::support::core::{self, config};
use crate::support::{routes, translator};

/// `Menu::ADMIN`.
pub const ADMIN: &str = "admin";

/// `Menu::CUSTOMER`.
pub const CUSTOMER: &str = "customer";

/// `Webkul\Core\Menu\MenuItem`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MenuItem {
    pub key: String,
    pub name: String,
    pub route: String,
    pub sort: i64,
    pub icon: String,
    pub children: Vec<MenuItem>,
}

impl MenuItem {
    pub fn have_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// `getUrl()`: `route($this->getRoute())`.
    pub fn url(&self) -> String {
        routes::url(&self.route, Vec::new()).unwrap_or_default()
    }

    /// `isActive()`: whether the current request is this item's page or one below it.
    pub fn is_active(&self, current_key: &str) -> bool {
        current_key == self.key || current_key.starts_with(&format!("{}.", self.key))
    }
}

/// `Webkul\Core\Menu`.
#[derive(Debug, Clone, Default)]
pub struct Menu {
    items: Vec<MenuItem>,
    config_menu: Vec<Value>,
    current_key: String,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    /// `addItem($menuItem)`.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// `getCurrentKey()`: the key of the menu item the current request belongs to, deepest first.
    pub fn current_key(&self) -> &str {
        &self.current_key
    }

    /// `getItems($area)`: the area's items the current admin may see, sorted by `sort`, built from
    /// `config('menu.<area>')` unless items were added already.
    pub fn items(&mut self, area: &str) -> laravel::Result<Vec<MenuItem>> {
        if area.is_empty() {
            return Err(laravel::Error::msg("Area must be provided to get menu items."));
        }

        let config_menu: Vec<Value> = config::get(&format!("menu.{area}"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        self.config_menu = match area {
            ADMIN => {
                let admin = core::try_current().and_then(|core| core.admin());
                config_menu
                    .into_iter()
                    .filter(|item| has_permission(admin.as_deref(), item["key"].as_str().unwrap_or_default()))
                    .collect()
            }
            CUSTOMER => {
                let core = core::try_current();
                let flag = |code: &str| core.as_ref().is_some_and(|core| core.config_flag(code));
                let hide_wishlist = !flag("customer.settings.wishlist.wishlist_option");
                let hide_gdpr = !flag("general.gdpr.settings.enabled");

                config_menu
                    .into_iter()
                    .filter(|item| {
                        let key = item["key"].as_str().unwrap_or_default();
                        !((key == "account.wishlist" && hide_wishlist)
                            || (key == "account.gdpr_data_request" && hide_gdpr))
                    })
                    .collect()
            }
            _ => config_menu,
        };

        if self.items.is_empty() {
            self.prepare_menu_items();
        }

        // PHP points each parent at its first child on the menu's own item objects, so every call
        // in a request links a parent one level deeper, down to the first leaf.
        for item in &mut self.items {
            remove_children_unauthorized_menu_item(item);
        }

        let mut items: Vec<MenuItem> = self.items.clone();
        items.sort_by_key(|item| item.sort);

        Ok(items)
    }

    /// `getCurrentActiveMenu($area)`: the item of the current request's first two key levels.
    pub fn current_active_menu(&mut self, area: &str) -> laravel::Result<Option<MenuItem>> {
        let items = self.items(area)?;
        let current_key = self.current_key.split('.').take(2).collect::<Vec<_>>().join(".");

        Ok(find_matching_item(&items, &current_key).cloned())
    }

    /// `prepareMenuItems()`: nest the configured items by their dotted keys, and find the one the
    /// current request belongs to.
    fn prepare_menu_items(&mut self) {
        let current_url = core::try_current()
            .map(|core| core.request().url.trim_end_matches('/').to_owned())
            .unwrap_or_default();
        let mut matched_length: Option<usize> = None;
        let mut nested = Map::new();

        for item in &self.config_menu {
            let key = item["key"].as_str().unwrap_or_default();
            let route = item["route"].as_str().unwrap_or_default();
            let item_url = routes::url(route, Vec::new()).unwrap_or_default();
            let item_url = item_url.trim_end_matches('/');

            let matches = !current_url.is_empty()
                && (current_url == item_url || current_url.starts_with(&format!("{item_url}/")));

            if matches && matched_length.is_none_or(|length| item_url.len() >= length) {
                matched_length = Some(item_url.len());
                self.current_key = key.to_owned();
            }

            insert_dotted(&mut nested, key, item);
        }

        for (key, menu_item) in &nested {
            let children = self.process_sub_menu_items(menu_item);
            self.add_item(menu_item_from(key.clone(), menu_item, children));
        }
    }

    /// `processSubMenuItems($menuItem)`: the array entries of a menu item, sorted by `sort`, as
    /// menu items with their own children.
    pub fn process_sub_menu_items(&self, menu_item: &Value) -> Vec<MenuItem> {
        let mut entries: Vec<&Value> = match menu_item {
            Value::Array(items) => items.iter().collect(),
            Value::Object(map) => map.values().collect(),
            _ => Vec::new(),
        };
        entries.sort_by_key(|entry| sort_of(entry));

        entries
            .into_iter()
            .filter(|entry| entry.is_array() || entry.is_object())
            .map(|entry| {
                let children = self.process_sub_menu_items(entry);
                let key = entry["key"].as_str().unwrap_or_default().to_owned();
                menu_item_from(key, entry, children)
            })
            .collect()
    }
}

fn menu_item_from(key: String, item: &Value, children: Vec<MenuItem>) -> MenuItem {
    MenuItem {
        key,
        name: translator::trans(item["name"].as_str().unwrap_or_default(), &[]),
        route: item["route"].as_str().unwrap_or_default().to_owned(),
        sort: sort_of(item),
        icon: item["icon"].as_str().unwrap_or_default().to_owned(),
        children,
    }
}

/// `collect()->sortBy('sort')` reads a missing sort as `null`, which sorts first.
fn sort_of(item: &Value) -> i64 {
    match &item["sort"] {
        Value::Number(number) => number.as_i64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        _ => i64::MIN,
    }
}

/// `Arr::undot(Arr::dot($menuWithDotNotation))`: the item stored under its dotted key, merged
/// into the parents its key names.
fn insert_dotted(nested: &mut Map<String, Value>, key: &str, item: &Value) {
    let mut segments = key.split('.').peekable();
    let mut target = nested;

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

/// `removeChildrenUnauthorizedMenuItem()`: an item with children links to its first child.
fn remove_children_unauthorized_menu_item(item: &mut MenuItem) {
    if let Some(first) = item.children.first_mut() {
        item.route = first.route.clone();
        remove_children_unauthorized_menu_item(first);
    }
}

fn find_matching_item<'a>(items: &'a [MenuItem], current_key: &str) -> Option<&'a MenuItem> {
    for item in items {
        if item.key == current_key {
            return Some(item);
        }

        if let Some(child) = find_matching_item(&item.children, current_key) {
            return Some(child);
        }
    }

    None
}
