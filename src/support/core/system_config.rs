//! Port of `Webkul\Core\SystemConfig`, `SystemConfig\Item` and `SystemConfig\ItemField`: the admin's
//! system configuration tree, read from `config('core')`.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::config;
use crate::models::tax::TaxCategory;
use crate::product::search::connection;
use crate::support::translator::trans;

/// The option lists a field names by a `Class@method` string, which the views can't query for
/// themselves: loaded once, before the tree is built.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OptionSources {
    /// `TaxCategoryRepository::getConfigOptions()`.
    pub tax_categories: Vec<Value>,
}

impl OptionSources {
    pub async fn load() -> laravel::Result<Self> {
        let mut tax_categories = vec![json!({
            "title": "admin::app.configuration.index.sales.taxes.categories.none",
            "value": 0,
        })];

        for category in TaxCategory::query().order_by(TaxCategory::id).get().await? {
            tax_categories.push(json!({ "title": category.name, "value": category.id }));
        }

        Ok(Self { tax_categories })
    }

    /// `app($class)->$method()` for the providers `config('core')` names.
    fn provide(&self, provider: &str) -> Vec<Value> {
        match provider {
            "Webkul\\Product\\Services\\Search\\SearchEngineOptions@getEngineOptions" => connection::engine_options(),
            "Webkul\\Product\\Services\\Search\\SearchEngineOptions@getContextOptions" => connection::context_options(),
            "Webkul\\Product\\Services\\Search\\SearchEngineOptions@getElasticAuthOptions" => {
                connection::elastic_auth_options()
            }
            "Webkul\\Tax\\Repositories\\TaxCategoryRepository@getConfigOptions" => self.tax_categories.clone(),
            other => {
                tracing::error!("the configuration option provider [{other}] is not ported");
                Vec::new()
            }
        }
    }
}

/// `system_config()`: every configuration item, built from `config('core')`.
#[derive(Debug, Clone)]
pub struct SystemConfig {
    items: Vec<Item>,
}

impl SystemConfig {
    /// The tree with its option providers loaded.
    pub async fn load() -> laravel::Result<Self> {
        Ok(Self::build(&OptionSources::load().await?))
    }

    /// `prepareConfigurationItems()`: `config('core')` keyed by each item's `key`, undotted into a
    /// tree whose top level is the items.
    pub fn build(sources: &OptionSources) -> Self {
        let sources = Arc::new(sources.clone());
        let mut tree = Map::new();

        if let Some(Value::Array(entries)) = config::get("core") {
            for entry in entries {
                let Some(key) = entry["key"].as_str() else {
                    continue;
                };

                let mut node = &mut tree;
                for segment in key.split('.') {
                    let slot = node
                        .entry(segment.to_owned())
                        .or_insert_with(|| Value::Object(Map::new()));
                    if !slot.is_object() {
                        *slot = Value::Object(Map::new());
                    }
                    node = slot.as_object_mut().expect("the slot is an object");
                }

                if let Value::Object(properties) = entry {
                    undot_merge(node, properties);
                }
            }
        }

        let mut items: Vec<Item> = tree
            .iter()
            .filter_map(|(slot, node)| Item::from_node(slot, node, &sources))
            .collect();

        items.sort_by_key(|item| item.sort.unwrap_or_default());

        Self { items }
    }

    /// `getItems()`: the top level items, by their `sort`.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// `getActiveConfigurationItem()`: the item `slug` names, or its child `slug2` names.
    pub fn active_item(&self, slug: Option<&str>, slug2: Option<&str>) -> Option<&Item> {
        let slug = slug.filter(|slug| !slug.is_empty())?;

        let item = self.items.iter().find(|item| item.key == slug)?;

        match slug2.filter(|slug2| !slug2.is_empty()) {
            Some(slug2) => item.child(slug2),
            None => Some(item),
        }
    }

    /// Every field of every item, depth first.
    pub fn fields(&self) -> Vec<ItemField> {
        fn collect(item: &Item, fields: &mut Vec<ItemField>) {
            fields.extend(item.fields());
            item.children.iter().for_each(|child| collect(child, fields));
        }

        let mut fields = Vec::new();
        self.items.iter().for_each(|item| collect(item, &mut fields));
        fields
    }
}

/// Laravel's `Arr::undot(Arr::dot(..))` of one item merged over what the tree already holds at
/// its key: nested arrays are merged leaf by leaf, a list by its indexes.
fn undot_merge(target: &mut Map<String, Value>, source: &Map<String, Value>) {
    for (key, value) in source {
        merge_value(target.entry(key.clone()).or_insert(Value::Null), value);
    }
}

fn merge_value(target: &mut Value, source: &Value) {
    match source {
        Value::Object(map) if !map.is_empty() => {
            if !target.is_object() {
                *target = Value::Object(Map::new());
            }
            undot_merge(target.as_object_mut().expect("the target is an object"), map);
        }
        Value::Array(items) if !items.is_empty() => {
            if !target.is_array() {
                *target = Value::Array(Vec::new());
            }
            let list = target.as_array_mut().expect("the target is a list");
            for (index, item) in items.iter().enumerate() {
                if list.len() <= index {
                    list.push(Value::Null);
                }
                merge_value(&mut list[index], item);
            }
        }
        leaf => *target = leaf.clone(),
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        other => Some(config::display(other)),
    }
}

fn sort_of(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// Port of `Webkul\Core\SystemConfig\Item`.
#[derive(Debug, Clone)]
pub struct Item {
    /// The key the parent holds this item under, the last segment of its `key`.
    pub slot: String,
    pub children: Vec<Item>,
    pub fields: Option<Vec<Value>>,
    pub icon: Option<String>,
    pub icon_class: Option<String>,
    pub info: Option<String>,
    pub key: String,
    pub name: String,
    pub route: Option<String>,
    pub sort: Option<i64>,
    pub layout: Option<Value>,
    sources: Arc<OptionSources>,
}

impl Item {
    /// `new Item(...)` from a node of the tree, its children by `processSubConfigItems`: the
    /// nested arrays carrying a `name`, by their `sort`.
    fn from_node(slot: &str, node: &Value, sources: &Arc<OptionSources>) -> Option<Self> {
        let Value::Object(properties) = node else {
            return None;
        };

        let key = properties.get("key").and_then(Value::as_str)?.to_owned();
        let name = properties.get("name").and_then(text)?;

        let mut children: Vec<(Option<i64>, &String, &Value)> = properties
            .iter()
            .map(|(slot, value)| (sort_of(&value["sort"]), slot, value))
            .collect();
        children.sort_by_key(|(sort, _, _)| sort.unwrap_or_default());

        let children = children
            .into_iter()
            .filter(|(_, _, value)| value.is_object() && value.get("name").is_some_and(|name| !name.is_null()))
            .filter_map(|(_, slot, value)| Item::from_node(slot, value, sources))
            .collect();

        Some(Self {
            slot: slot.to_owned(),
            children,
            fields: match properties.get("fields") {
                Some(Value::Array(fields)) => Some(fields.clone()),
                _ => None,
            },
            icon: properties.get("icon").and_then(text),
            icon_class: properties.get("icon_class").and_then(text),
            info: properties.get("info").and_then(text).map(|info| trans(&info, &[])),
            key,
            name: trans(&name, &[]),
            route: properties.get("route").and_then(text),
            sort: properties.get("sort").and_then(sort_of),
            layout: properties.get("layout").filter(|layout| !layout.is_null()).cloned(),
            sources: Arc::clone(sources),
        })
    }

    /// `getChildren()[$slot]`.
    pub fn child(&self, slot: &str) -> Option<&Item> {
        self.children.iter().find(|child| child.slot == slot)
    }

    /// `getFields()`.
    pub fn fields(&self) -> Vec<ItemField> {
        self.fields
            .iter()
            .flatten()
            .map(|field| ItemField::new(&self.key, field, &self.sources))
            .collect()
    }

    /// `showsTitleSection()`, `showsSaveButton()`, `showsChannelSwitcher()` and
    /// `showsLocaleSwitcher()`: everything is shown unless the item's `layout` turns it off.
    pub fn shows(&self, element: &str) -> bool {
        match self.layout.as_ref().and_then(|layout| layout.get(element)) {
            None | Some(Value::Null) => true,
            Some(value) => config::is_truthy(value),
        }
    }

    /// The item as the panel's configuration screens read it (`$systemConfig()` in the panel's
    /// runtime): its public properties, what `showsTitleSection()` and the other `shows*()`
    /// answer, and its children, recursively; its fields too when `with_fields`.
    #[must_use]
    pub fn to_panel(&self, with_fields: bool) -> Value {
        json!({
            "slot": self.slot,
            "key": self.key,
            "name": self.name,
            "info": self.info,
            "icon": self.icon,
            "icon_class": self.icon_class,
            "route": self.route,
            "sort": self.sort,
            "layout": self.layout,
            "shows": {
                "title_section": self.shows("title_section"),
                "save_button": self.shows("save_button"),
                "channel_switcher": self.shows("channel_switcher"),
                "locale_switcher": self.shows("locale_switcher"),
            },
            "children": self.children.iter().map(|child| child.to_panel(with_fields)).collect::<Vec<_>>(),
            "fields": if with_fields {
                self.fields().iter().map(ItemField::to_panel).collect::<Vec<_>>()
            } else {
                Vec::new()
            },
        })
    }

    /// The item as `json_encode` writes it: its public properties.
    pub fn to_json(&self) -> Value {
        let children = if self.children.is_empty() {
            json!([])
        } else {
            Value::Object(
                self.children
                    .iter()
                    .map(|child| (child.slot.clone(), child.to_json()))
                    .collect(),
            )
        };

        json!({
            "children": children,
            "fields": self.fields,
            "icon": self.icon,
            "icon_class": self.icon_class,
            "info": self.info,
            "key": self.key,
            "name": self.name,
            "route": self.route,
            "sort": self.sort,
            "layout": self.layout,
        })
    }
}

/// Rules Laravel applies on its own, which Vee Validate has no validator for.
const SERVER_ONLY_RULES: [&str; 7] = ["nullable", "sometimes", "present", "filled", "bail", "gte", "lte"];

/// Port of `Webkul\Core\SystemConfig\ItemField`.
#[derive(Debug, Clone)]
pub struct ItemField {
    pub item_key: String,
    pub name: String,
    pub title: String,
    pub info: Option<String>,
    pub r#type: String,
    pub path: Option<String>,
    pub validation: Option<String>,
    pub depends: Option<String>,
    pub default: Option<String>,
    pub channel_based: Option<bool>,
    pub locale_based: Option<bool>,
    pub placeholder: Option<String>,
    pub options: Value,
}

impl ItemField {
    fn new(item_key: &str, field: &Value, sources: &OptionSources) -> Self {
        let flag = |key: &str| match &field[key] {
            Value::Null => None,
            value => Some(config::is_truthy(value)),
        };

        let options = match &field["options"] {
            Value::Array(options) => Value::Array(options.iter().map(option).collect()),
            Value::Object(options) => Value::Object(
                options
                    .iter()
                    .map(|(key, value)| (key.clone(), option(value)))
                    .collect(),
            ),
            Value::String(provider) => Value::Array(sources.provide(provider).iter().map(option).collect()),
            _ => json!([]),
        };

        Self {
            item_key: item_key.to_owned(),
            name: text(&field["name"]).unwrap_or_default(),
            title: text(&field["title"]).unwrap_or_default(),
            info: text(&field["info"]),
            r#type: text(&field["type"]).unwrap_or_default(),
            path: text(&field["path"]),
            validation: text(&field["validation"]),
            depends: text(&field["depends"]),
            default: text(&field["default"]),
            channel_based: flag("channel_based"),
            locale_based: flag("locale_based"),
            placeholder: text(&field["placeholder"]),
            options,
        }
    }

    /// `getNameKey()`: the field's configuration code.
    pub fn name_key(&self) -> String {
        format!("{}.{}", self.item_key, self.name)
    }

    /// `getValidations()`: the rules Vee Validate reads in the browser, without the ones only
    /// Laravel understands, under the names Vee Validate knows them by.
    pub fn validations(&self) -> String {
        let Some(validation) = self.validation.as_deref().filter(|validation| !validation.is_empty()) else {
            return String::new();
        };

        validation
            .split('|')
            .filter(|rule| !SERVER_ONLY_RULES.contains(&rule.split(':').next().unwrap_or_default()))
            .map(|rule| self.to_vee_validate_rule(rule))
            .filter(|rule| !rule.is_empty())
            .collect::<Vec<_>>()
            .join("|")
    }

    /// `isRequired()`.
    pub fn is_required(&self) -> &'static str {
        if self.validations().contains("required") {
            "required"
        } else {
            ""
        }
    }

    /// `getNameField($key)`: a dotted key as a form field name, `a[b][c]`.
    pub fn name_field(&self, key: Option<&str>) -> String {
        let key = key.map_or_else(|| self.name_key(), str::to_owned);

        key.split('.')
            .enumerate()
            .map(|(index, field)| {
                if index == 0 {
                    field.to_owned()
                } else {
                    format!("[{field}]")
                }
            })
            .collect()
    }

    /// `getDependFieldName()`.
    pub fn depend_field_name(&self) -> String {
        match self
            .depends
            .as_deref()
            .filter(|depends| !depends.is_empty() && *depends != "0")
        {
            Some(depends) => {
                let sibling = depends.split(':').next().unwrap_or_default();
                self.name_field(Some(&format!("{}.{sibling}", self.item_key)))
            }
            None => String::new(),
        }
    }

    /// `getDependFieldValue()`.
    pub fn depend_field_value(&self) -> String {
        match self
            .depends
            .as_deref()
            .filter(|depends| !depends.is_empty() && *depends != "0")
        {
            Some(depends) => depends.split(':').next_back().unwrap_or_default().to_owned(),
            None => String::new(),
        }
    }

    /// `toVeeValidateRule($rule)`: `max` and `min` of a text field are lengths, of a number field
    /// values; `numeric` of a text field is `decimal`.
    fn to_vee_validate_rule(&self, rule: &str) -> String {
        let name = rule.split(':').next().unwrap_or_default();

        let mapped = match (name, self.r#type.as_str()) {
            ("max", "text") => "max",
            ("max", "number") => "max_value",
            ("min", "text") => "min",
            ("min", "number") => "min_value",
            ("numeric", "text") => "decimal",
            _ => return rule.to_owned(),
        };

        rule.replacen(name, mapped, 1)
    }

    /// The field as the panel's configuration screens read it: `to_json()`'s properties, with
    /// what `getNameKey()`, `getNameField()`, `getValidations()`, `isRequired()`,
    /// `getDependFieldName()` and `getDependFieldValue()` answer.
    #[must_use]
    pub fn to_panel(&self) -> Value {
        let mut panel = self.to_json();
        if let Value::Object(map) = &mut panel {
            map.insert("name_key".to_owned(), json!(self.name_key()));
            map.insert("name_field".to_owned(), json!(self.name_field(None)));
            map.insert("validations".to_owned(), json!(self.validations()));
            map.insert("is_required".to_owned(), json!(self.is_required()));
            map.insert("depend_field_name".to_owned(), json!(self.depend_field_name()));
            map.insert("depend_field_value".to_owned(), json!(self.depend_field_value()));
        }
        panel
    }

    /// The field as `json_encode` writes it: its public properties.
    pub fn to_json(&self) -> Value {
        json!({
            "item_key": self.item_key,
            "name": self.name,
            "title": self.title,
            "info": self.info,
            "type": self.r#type,
            "path": self.path,
            "validation": self.validation,
            "depends": self.depends,
            "default": self.default,
            "channel_based": self.channel_based,
            "locale_based": self.locale_based,
            "placeholder": self.placeholder,
            "options": self.options,
            "is_visible": true,
        })
    }

    /// `toArray()`.
    pub fn to_array(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "info": self.info.clone().unwrap_or_default(),
            "type": self.r#type,
            "path": self.path,
            "depends": self.depends,
            "validation": self.validations(),
            "default": self.default,
            "channel_based": self.channel_based,
            "locale_based": self.locale_based,
            "placeholder": self.placeholder,
            "options": self.options,
            "item_key": self.item_key,
        })
    }
}

/// An option as `getOptions()` gives it: its title translated.
fn option(option: &Value) -> Value {
    json!({
        "title": trans(&text(&option["title"]).unwrap_or_default(), &[]),
        "value": option["value"],
    })
}
