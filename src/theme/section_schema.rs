//! Port of `Webkul\Theme\SectionSchema`: the section types a theme offers and the fields the
//! editor draws for each.

use serde_json::{Map, Value};

use super::section_types::{self, SectionType};
use super::{InvalidSectionType, SectionTypeEnum};
use crate::support::core::config;

pub const TEXT: &str = "text";
pub const TEXTAREA: &str = "textarea";
pub const IMAGE: &str = "image";
pub const CODE: &str = "code";
pub const NUMBER: &str = "number";
pub const REPEATER: &str = "repeater";
pub const FILTERS: &str = "filters";

/// Port of `SectionSchema::types`: the section types the theme's `customize.sections` declares,
/// in its order and each once (every core type when it declares none), keyed by code. A declared
/// entry that is not a section type is skipped and reported as `InvalidSectionType`.
pub fn types(theme_code: Option<&str>) -> Vec<SectionType> {
    let declared = theme_code
        .filter(|code| !code.is_empty())
        .and_then(|code| config::get(&format!("themes.shop.{code}.customize.sections")))
        .filter(|declared| !declared.is_null());

    let entries: Vec<Value> = match declared {
        Some(Value::Array(entries)) => entries.clone(),
        Some(Value::Object(entries)) => entries.values().cloned().collect(),
        Some(entry) => vec![entry.clone()],
        None => SectionTypeEnum::values().into_iter().map(Value::from).collect(),
    };

    let mut types: Vec<SectionType> = Vec::new();

    for entry in entries {
        let Some(r#type) = resolve(&entry) else {
            continue;
        };

        if !types.iter().any(|known| known.code == r#type.code) {
            types.push(r#type);
        }
    }

    types
}

/// Port of `SectionSchema::type`: the type the theme handles a code with, else the core type of
/// that code, else none.
pub fn type_(theme_code: Option<&str>, code: Option<&str>) -> Option<SectionType> {
    let code = code.filter(|code| !code.trim().is_empty())?;

    if let Some(r#type) = types(theme_code).into_iter().find(|r#type| r#type.code == code) {
        return Some(r#type);
    }

    SectionTypeEnum::try_from_value(code).map(SectionType::core)
}

/// Port of `SectionSchema::all`: the fields of every type the theme offers, keyed by code.
pub async fn all(theme_code: Option<&str>) -> laravel::Result<Map<String, Value>> {
    let mut all = Map::new();

    for r#type in types(theme_code) {
        all.insert(r#type.code.clone(), Value::Array(r#type.fields().await?));
    }

    Ok(all)
}

/// Port of `SectionSchema::for`: the fields of one type, empty for a type nobody handles.
pub async fn for_(r#type: &str, theme_code: Option<&str>) -> laravel::Result<Vec<Value>> {
    match type_(theme_code, Some(r#type)) {
        Some(r#type) => r#type.fields().await,
        None => Ok(Vec::new()),
    }
}

/// Port of `SectionSchema::keysFor`: the keys of one type's top-level fields.
pub async fn keys_for(r#type: &str, theme_code: Option<&str>) -> laravel::Result<Vec<String>> {
    Ok(for_(r#type, theme_code)
        .await?
        .iter()
        .filter_map(|field| field.get("key"))
        .map(|key| match key {
            Value::String(key) => key.clone(),
            other => other.to_string(),
        })
        .collect())
}

/// `SectionSchema::resolve($entry)`: a core enum value or a section type class, reporting and
/// skipping anything else so one bad entry cannot take the editor down.
fn resolve(entry: &Value) -> Option<SectionType> {
    if let Some(text) = entry.as_str() {
        let class = match SectionTypeEnum::try_from_value(text) {
            Some(core) => core.class_name(),
            None => text,
        };

        if let Some(r#type) = section_types::make(class) {
            return Some(r#type);
        }
    }

    let named = match entry {
        Value::String(text) => text.clone(),
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Number(number) if number.is_f64() => "float".to_owned(),
        Value::Number(_) => "int".to_owned(),
        Value::Array(_) | Value::Object(_) => "array".to_owned(),
    };

    laravel::report(InvalidSectionType(named));

    None
}
