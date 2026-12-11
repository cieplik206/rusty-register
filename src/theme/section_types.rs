//! Port of `Webkul\Theme\Sections\*`: what a section type is called, how the editor draws it, and
//! how its options are cleaned and reshaped between the editor and storage.
//!
//! PHP themes extend a core type by subclassing it and overriding its properties; here a type is a
//! value, so a theme's type starts from a core one and changes its fields.

use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock, RwLock};

use laravel::str::Str;
use regex::Regex;
use serde_json::{Map, Value, json};

use super::{SectionTypeEnum, section_schema};
use crate::models::category::{Category, CategoryTranslation};
use crate::product::toolbar;
use crate::support::purify::{self, PurifyConfig};
use crate::support::translator::{self, trans};

/// `SectionType::ALLOWED_URL_SCHEMES`: the schemes a link of a section may use.
pub const ALLOWED_URL_SCHEMES: [&str; 4] = ["http", "https", "mailto", "tel"];

/// A section type, as `Webkul\Theme\Sections\SectionType` and its subclasses describe one.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionType {
    /// The PHP class the type stands for, which a theme names in `customize.sections`.
    pub class: String,
    pub code: String,
    /// The translation key of the type's title; without one the title is the code as a headline.
    pub title: Option<String>,
    pub icon: String,
    /// A channel holds at most one section of the type.
    pub singleton: bool,
    /// The type keeps its place at the end of the page.
    pub pinned: bool,
    /// The layout draws the type rather than the home page.
    pub layout: bool,
    pub kind: Kind,
}

/// The core behaviour a section type has: which fields the editor shows and how options are
/// cleaned and reshaped.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// `SectionType` itself: no fields, options kept as they are.
    Plain,
    ImageCarousel,
    /// `ProductCarousel`, with the filters a theme adds after the core ones (`filterKeys()`).
    ProductCarousel {
        extra_filter_keys: Vec<Value>,
    },
    CategoryCarousel,
    /// `FooterLinks`, holding at most `max_columns` columns when set.
    FooterLinks {
        max_columns: Option<usize>,
    },
    StaticContent,
    ServicesContent,
}

impl SectionType {
    /// A section type of a theme's own (`class X extends SectionType`), with the base class's
    /// defaults.
    pub fn plain(class: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            code: code.into(),
            title: None,
            icon: "icon-cms".to_owned(),
            singleton: false,
            pinned: false,
            layout: false,
            kind: Kind::Plain,
        }
    }

    /// The core type of a `SectionTypeEnum` case, as `app($case->getClassName())` builds it.
    pub fn core(case: SectionTypeEnum) -> Self {
        let core = |icon: &str, title: &str, kind: Kind| Self {
            class: case.class_name().to_owned(),
            code: case.value().to_owned(),
            title: Some(format!("admin::app.appearance.sections.create.type.{title}")),
            icon: icon.to_owned(),
            singleton: false,
            pinned: false,
            layout: false,
            kind,
        };

        match case {
            SectionTypeEnum::ImageCarousel => core("icon-image", "image-carousel", Kind::ImageCarousel),
            SectionTypeEnum::ProductCarousel => core(
                "icon-product",
                "product-carousel",
                Kind::ProductCarousel {
                    extra_filter_keys: Vec::new(),
                },
            ),
            SectionTypeEnum::CategoryCarousel => core("icon-folder", "category-carousel", Kind::CategoryCarousel),
            SectionTypeEnum::FooterLinks => Self {
                singleton: true,
                pinned: true,
                layout: true,
                ..core("icon-list", "footer-links", Kind::FooterLinks { max_columns: None })
            },
            SectionTypeEnum::StaticContent => core("icon-cms", "static-content", Kind::StaticContent),
            SectionTypeEnum::ServicesContent => Self {
                singleton: true,
                pinned: true,
                layout: true,
                ..core("icon-store", "services-content", Kind::ServicesContent)
            },
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn icon(&self) -> &str {
        &self.icon
    }

    pub fn is_singleton(&self) -> bool {
        self.singleton
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    pub fn renders_in_layout(&self) -> bool {
        self.layout
    }

    /// Port of `FooterLinks::getMaxColumns`.
    pub fn max_columns(&self) -> Option<usize> {
        match self.kind {
            Kind::FooterLinks { max_columns } => max_columns,
            _ => None,
        }
    }

    /// Port of `SectionType::getTitle`: the translated title, else the code as a headline.
    pub fn title(&self) -> String {
        match &self.title {
            Some(title) if !title.is_empty() => trans(title, &[]),
            _ => self.code.headline(),
        }
    }

    /// Port of `SectionType::getFields` and its overrides: the fields the editor's drawer shows,
    /// each with a `key`, a `type` (`SectionSchema` constants) and a translated `label`.
    ///
    /// The carousels' filters list the store's categories and page sizes, read from the database
    /// as PHP reads them, so the fields are built asynchronously.
    pub async fn fields(&self) -> laravel::Result<Vec<Value>> {
        Ok(match &self.kind {
            Kind::Plain => Vec::new(),
            Kind::ImageCarousel => vec![json!({
                "key": "images",
                "type": section_schema::REPEATER,
                "label": label("slider"),
                "add_label": label("slider-add-btn"),
                "fields": [
                    { "key": "image", "type": section_schema::IMAGE, "label": label("slider-image") },
                    { "key": "title", "type": section_schema::TEXT, "label": label("image-title") },
                    { "key": "link", "type": section_schema::TEXT, "label": label("link") },
                    { "key": "starts_at", "type": "datetime", "label": label("slide-starts"), "timezone": crate::support::php::timezone() },
                    { "key": "ends_at", "type": "datetime", "label": label("slide-ends"), "timezone": crate::support::php::timezone() },
                ],
            })],
            Kind::ProductCarousel { extra_filter_keys } => {
                let mut keys = product_filter_keys().await?;
                keys.extend(extra_filter_keys.iter().cloned());

                vec![
                    json!({ "key": "title", "type": section_schema::TEXT, "label": label("filter-title") }),
                    json!({
                        "key": "filters",
                        "type": section_schema::FILTERS,
                        "label": label("filters"),
                        "add_label": label("add-filter-btn"),
                        "keys": keys,
                    }),
                ]
            }
            Kind::CategoryCarousel => vec![json!({
                "key": "filters",
                "type": section_schema::FILTERS,
                "label": label("filters"),
                "add_label": label("add-filter-btn"),
                "keys": category_filter_keys().await?,
            })],
            Kind::FooterLinks { max_columns } => {
                let mut field = Map::new();
                field.insert("key".to_owned(), json!("columns"));
                field.insert("type".to_owned(), json!(section_schema::REPEATER));
                field.insert("label".to_owned(), json!(label("columns")));
                field.insert("add_label".to_owned(), json!(label("add-column")));
                if let Some(max) = max_columns {
                    field.insert("max".to_owned(), json!(max));
                }
                field.insert(
                    "fields".to_owned(),
                    json!([{
                        "key": "links",
                        "type": section_schema::REPEATER,
                        "label": label("footer-link"),
                        "add_label": label("add-link"),
                        "fields": [
                            { "key": "title", "type": section_schema::TEXT, "label": label("footer-title") },
                            { "key": "url", "type": section_schema::TEXT, "label": label("url") },
                        ],
                    }]),
                );

                vec![Value::Object(field)]
            }
            Kind::StaticContent => vec![
                json!({ "key": "html", "type": section_schema::CODE, "language": "html", "label": label("html") }),
                json!({ "key": "css", "type": section_schema::CODE, "language": "css", "label": label("css") }),
            ],
            Kind::ServicesContent => vec![json!({
                "key": "services",
                "type": section_schema::REPEATER,
                "label": label("services-content.services"),
                "add_label": label("services-content.add-btn"),
                "fields": [
                    { "key": "service_icon", "type": section_schema::TEXT, "label": label("services-content.service-icon") },
                    { "key": "title", "type": section_schema::TEXT, "label": label("services-content.title") },
                    { "key": "description", "type": section_schema::TEXTAREA, "label": label("services-content.description") },
                ],
            })],
        })
    }

    /// Port of `SectionType::sanitize` and its overrides: the options with unsafe HTML, CSS and
    /// links cleaned out before they are stored.
    pub fn sanitize(&self, options: Value) -> Value {
        let Value::Object(mut options) = options else {
            return options;
        };

        match &self.kind {
            Kind::ImageCarousel => {
                if let Some(images) = options.get_mut("images") {
                    for image in items_mut(images) {
                        if let Value::Object(image) = image
                            && let Some(link) = image.get_mut("link")
                        {
                            *link = Value::String(sanitize_url(link));
                        }
                    }
                }
            }
            Kind::FooterLinks { .. } => {
                let keys: Vec<String> = stored_columns(&options).into_iter().map(|(key, _)| key).collect();

                for key in keys {
                    let Some(column) = options.get_mut(&key) else {
                        continue;
                    };

                    for link in items_mut(column) {
                        if let Value::Object(link) = link
                            && let Some(url) = link.get_mut("url")
                        {
                            *url = Value::String(sanitize_url(url));
                        }
                    }
                }
            }
            Kind::StaticContent => {
                if let Some(html) = options.get_mut("html") {
                    *html = Value::String(sanitize_html(&php_string(html)));
                }

                if let Some(css) = options.get_mut("css") {
                    *css = Value::String(sanitize_css(&php_string(css)));
                }
            }
            _ => {}
        }

        Value::Object(options)
    }

    /// Port of `SectionType::prepareForEditor` and its overrides: the stored options reshaped as
    /// the editor's fields read them.
    pub fn prepare_for_editor(&self, options: Value) -> Value {
        let Kind::FooterLinks { .. } = self.kind else {
            return options;
        };

        // A PHP list holds no `column_N` keys, so it reads as a footer without columns.
        let options = match options {
            Value::Object(options) => options,
            Value::Array(_) => Map::new(),
            other => return other,
        };

        if options.contains_key("columns") {
            return Value::Object(options);
        }

        let columns: Vec<Value> = stored_columns(&options)
            .into_iter()
            .map(|(_, links)| json!({ "links": php_array_values(links) }))
            .collect();

        json!({ "columns": columns })
    }

    /// Port of `SectionType::prepareForStorage` and its overrides: the editor's options reshaped
    /// as the storefront reads them.
    pub fn prepare_for_storage(&self, options: Value) -> Value {
        let Kind::FooterLinks { max_columns } = self.kind else {
            return options;
        };

        let Value::Object(options) = options else {
            return options;
        };

        let Some(columns) = options.get("columns") else {
            return Value::Object(options);
        };

        let mut stored: Vec<Vec<Value>> = php_array_values(columns)
            .into_iter()
            .map(|column| {
                let links = column.get("links").cloned().unwrap_or(Value::Null);

                php_array_values(&links)
                    .into_iter()
                    .filter(is_filled_link)
                    .collect::<Vec<_>>()
            })
            .filter(|links| !links.is_empty())
            .collect();

        if let Some(max) = max_columns.filter(|max| *max > 0) {
            stored.truncate(max);
        }

        Value::Object(
            stored
                .into_iter()
                .enumerate()
                .map(|(index, links)| (format!("column_{}", index + 1), Value::Array(links)))
                .collect(),
        )
    }

    /// Port of `SectionType::toArray`: the code, title, icon and flags the editor lists types by.
    pub fn to_array(&self) -> Value {
        json!({
            "code": self.code(),
            "title": self.title(),
            "icon": self.icon(),
            "is_singleton": self.is_singleton(),
            "is_pinned": self.is_pinned(),
        })
    }
}

/// `SectionType::label($key)`: the translated label of a core editor field.
fn label(key: &str) -> String {
    trans(&format!("admin::app.appearance.sections.edit.{key}"), &[])
}

/// `ProductCarousel::filterKeys()`.
async fn product_filter_keys() -> laravel::Result<Vec<Value>> {
    let orders: Vec<Value> = toolbar::available_orders()
        .into_iter()
        .map(|order| json!({ "value": order.value, "label": order.title }))
        .collect();

    Ok(vec![
        json!({ "value": "sort", "label": label("sort"), "options": orders }),
        json!({ "value": "limit", "label": label("limit"), "options": limit_options().await? }),
        json!({ "value": "category_id", "label": label("category-id"), "options": category_options().await? }),
        json!({ "value": "featured", "label": label("featured"), "options": yes_no() }),
        json!({ "value": "new", "label": label("new"), "options": yes_no() }),
    ])
}

/// `CategoryCarousel::filterKeys()`.
async fn category_filter_keys() -> laravel::Result<Vec<Value>> {
    Ok(vec![
        json!({
            "value": "sort",
            "label": label("sort"),
            "options": [
                { "value": "asc", "label": label("asc") },
                { "value": "desc", "label": label("desc") },
            ],
        }),
        json!({ "value": "limit", "label": label("limit"), "options": limit_options().await? }),
        json!({
            "value": "parent_id",
            "label": label("parent-id"),
            "options": category_options().await?,
            "multiple": true,
        }),
    ])
}

/// `SectionType::categoryOptions()`: every category, labelled with its path below the root so
/// namesakes can be told apart, sorted by label.
async fn category_options() -> laravel::Result<Vec<Value>> {
    let categories = Category::query().order_by(Category::id).get().await?;
    let translations = CategoryTranslation::query().get().await?;

    let locale = translator::locale();
    let fallback = translator::fallback_locale();

    let name_of = |id: u32| -> String {
        let in_locale = |locale: &str| {
            translations
                .iter()
                .find(|translation| translation.category_id == id && translation.locale == locale)
                .map(|translation| translation.name.clone())
        };

        in_locale(&locale).or_else(|| in_locale(&fallback)).unwrap_or_default()
    };

    let names: HashMap<u32, String> = categories
        .iter()
        .map(|category| (category.id, name_of(category.id)))
        .collect();
    let parents: HashMap<u32, Option<u32>> = categories
        .iter()
        .map(|category| (category.id, category.parent_id))
        .collect();

    let mut options: Vec<(String, String)> = categories
        .iter()
        .map(|category| {
            let mut path: Vec<String> = Vec::new();
            let mut id = Some(category.id);

            while let Some(current) = id.filter(|id| *id != 0) {
                let Some(name) = names.get(&current) else {
                    break;
                };

                path.insert(0, name.clone());
                id = parents.get(&current).copied().flatten();
            }

            let label = if path.len() > 1 {
                path[1..].join(" / ")
            } else {
                path.first().cloned().unwrap_or_default()
            };

            (category.id.to_string(), label)
        })
        .collect();

    options.sort_by(|a, b| a.1.cmp(&b.1));

    Ok(options
        .into_iter()
        .map(|(value, label)| json!({ "value": value, "label": label }))
        .collect())
}

/// `SectionType::limitOptions()`: the page sizes a carousel may show.
async fn limit_options() -> laravel::Result<Vec<Value>> {
    Ok(toolbar::available_limits()
        .await?
        .into_iter()
        .map(|limit| json!({ "value": limit.to_string(), "label": limit.to_string() }))
        .collect())
}

/// `SectionType::yesNo()`.
fn yes_no() -> Vec<Value> {
    vec![
        json!({ "value": "0", "label": label("no") }),
        json!({ "value": "1", "label": label("yes") }),
    ]
}

/// `SectionType::sanitizeHtml($html)`: `Purify` without script, iframe and form elements.
fn sanitize_html(html: &str) -> String {
    purify::clean_with(
        html,
        &PurifyConfig {
            allowed: None,
            forbidden_elements: vec!["script".to_owned(), "iframe".to_owned(), "form".to_owned()],
            allowed_css_properties: None,
        },
    )
}

/// `SectionType::sanitizeUrl($url)`: the link, or nothing when its scheme is not one of
/// [`ALLOWED_URL_SCHEMES`].
fn sanitize_url(url: &Value) -> String {
    static SCHEME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^([a-z][a-z0-9+.\-]*):").expect("the scheme pattern compiles"));

    let url = match url {
        Value::String(url) => url.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) => String::new(),
        _ => return String::new(),
    };

    let url = url.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).to_owned();

    let normalized: String = url
        .chars()
        .filter(|c| !(('\x00'..='\x20').contains(c) || *c == '\x7F'))
        .collect();

    if let Some(scheme) = SCHEME.captures(&normalized)
        && !ALLOWED_URL_SCHEMES.contains(&scheme[1].to_lowercase().as_str())
    {
        return String::new();
    }

    url
}

/// `SectionType::sanitizeCss($css)`: styles that cannot close the style block they are written
/// into.
fn sanitize_css(css: &str) -> String {
    static CLOSING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)</style").expect("the closing tag pattern compiles"));

    CLOSING.replace_all(&css.replace('\0', ""), r"<\/style").into_owned()
}

/// `FooterLinks::storedColumns($options)`: the `column_N` keys, in natural order.
fn stored_columns(options: &Map<String, Value>) -> Vec<(String, &Value)> {
    static COLUMN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^column_\d+$").expect("the column pattern compiles"));

    let mut columns: Vec<(String, &Value)> = options
        .iter()
        .filter(|(key, _)| COLUMN.is_match(key))
        .map(|(key, value)| (key.clone(), value))
        .collect();

    columns.sort_by(|a, b| natural_cmp(&a.0, &b.0));

    columns
}

/// PHP's `strnatcmp` for the `column_N` keys: the text before the number, then the number.
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let split = |key: &str| {
        let digits = key.trim_start_matches(|c: char| !c.is_ascii_digit());
        let prefix = key[..key.len() - digits.len()].to_owned();
        (prefix, digits.parse::<u64>().unwrap_or(0))
    };

    split(a).cmp(&split(b))
}

/// `FooterLinks::isFilledLink($link)`: the link carries a title or a url.
fn is_filled_link(link: &Value) -> bool {
    let filled = |key: &str| match link.get(key) {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(_) => true,
    };

    filled("title") || filled("url")
}

/// `array_values((array) $value)`.
fn php_array_values(value: &Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(items) => items.clone(),
        Value::Object(map) => map.values().cloned().collect(),
        scalar => vec![scalar.clone()],
    }
}

/// The items of a PHP array, whether it decoded as a list or a map.
fn items_mut(value: &mut Value) -> Vec<&mut Value> {
    match value {
        Value::Array(items) => items.iter_mut().collect(),
        Value::Object(map) => map.values_mut().collect(),
        _ => Vec::new(),
    }
}

/// `(string) $value`.
fn php_string(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        other => other.to_string(),
    }
}

type Constructor = fn() -> SectionType;

fn registry() -> &'static RwLock<HashMap<String, Constructor>> {
    static REGISTRY: OnceLock<RwLock<HashMap<String, Constructor>>> = OnceLock::new();
    REGISTRY.get_or_init(RwLock::default)
}

/// Makes a section type class known, so a theme may name it in `customize.sections` (PHP autoloads
/// the class).
pub fn register(class: &str, make: Constructor) {
    registry()
        .write()
        .expect("the section type registry is not poisoned")
        .insert(class.to_owned(), make);
}

/// `app($class)`: the section type a class stands for, if it is a core type or a registered one.
pub fn make(class: &str) -> Option<SectionType> {
    if let Some(case) = SectionTypeEnum::CASES
        .into_iter()
        .find(|case| case.class_name() == class)
    {
        return Some(SectionType::core(case));
    }

    let make = *registry()
        .read()
        .expect("the section type registry is not poisoned")
        .get(class)?;

    Some(make())
}
