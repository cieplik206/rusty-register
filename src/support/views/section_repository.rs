//! `@inject('sectionRepository', SectionRepository::class)` in the storefront's layout: the
//! preview mark and the footer and services sections, which
//! [`load_layout_sections`](crate::theme::sections::load_layout_sections) loads before the views
//! render.

use std::sync::Arc;

use minijinja::value::{Object, Value};
use minijinja::{Error, ErrorKind, State};

use super::section_object::section_objects;
use crate::support::core;
use crate::support::purify;
use crate::theme::section_schema;
use crate::theme::sections::LAYOUT_SECTIONS;

/// `section_repository()`.
pub fn section_repository() -> Value {
    Value::from_object(SectionRepositoryObject)
}

#[derive(Debug)]
pub struct SectionRepositoryObject;

impl SectionRepositoryObject {
    fn loaded() -> serde_json::Value {
        core::try_current()
            .and_then(|core| core.view_data(LAYOUT_SECTIONS))
            .unwrap_or(serde_json::Value::Null)
    }

    /// `findAllOfType($type, $channelId, $themeCode, $locale)`, for the current channel.
    fn all_of_type(r#type: &str) -> Result<Value, Error> {
        let sections = Self::loaded()["types"][r#type].clone();

        section_objects(Value::from_serialize(match sections {
            serde_json::Value::Array(sections) => sections,
            _ => Vec::new(),
        }))
    }
}

impl Object for SectionRepositoryObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "isPreviewing" => Ok(Value::from(Self::loaded()["previewing"].as_bool().unwrap_or(false))),
            "findAllOfType" => {
                let r#type = args.first().and_then(Value::as_str).unwrap_or_default();

                Self::all_of_type(r#type)
            }
            "findOneOfType" => {
                let r#type = args.first().and_then(Value::as_str).unwrap_or_default();

                Ok(Self::all_of_type(r#type)?
                    .try_iter()?
                    .next()
                    .unwrap_or_else(|| Value::from(())))
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("{method}() is not ported for the section repository"),
            )),
        }
    }
}

/// `footer_link_columns($section)`: the footer's columns as the layout lists them,
/// `collect($section?->getTypeInstance()?->sanitize((array) $section->options) ?? [])
/// ->map(fn ($links) => array_filter((array) $links, fn ($link) => filled($link['title'] ?? null)))
/// ->filter()`.
pub fn footer_link_columns(section: Value) -> Result<Value, Error> {
    if section.is_none() || section.is_undefined() {
        return Ok(Value::from_serialize(serde_json::Map::new()));
    }

    let text = |key: &str| {
        section
            .get_attr(key)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
    };

    let Some(r#type) = section_schema::type_(text("theme_code").as_deref(), text("type").as_deref()) else {
        return Ok(Value::from_serialize(serde_json::Map::new()));
    };

    let options = serde_json::to_value(section.get_attr("options")?)
        .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;

    let options = match options {
        serde_json::Value::Object(_) => options,
        serde_json::Value::Null => serde_json::Value::Object(serde_json::Map::new()),
        other => serde_json::json!([other]),
    };

    let filled = |link: &serde_json::Value| match link.get("title") {
        None | Some(serde_json::Value::Null) => false,
        Some(serde_json::Value::String(title)) => !title.trim().is_empty(),
        Some(serde_json::Value::Array(items)) => !items.is_empty(),
        Some(_) => true,
    };

    let mut columns = serde_json::Map::new();

    let sanitized = r#type.sanitize(options);

    let entries: Vec<(String, serde_json::Value)> = match sanitized {
        serde_json::Value::Object(map) => map.into_iter().collect(),
        serde_json::Value::Array(items) => items
            .into_iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect(),
        _ => Vec::new(),
    };

    for (key, links) in entries {
        let links: serde_json::Map<String, serde_json::Value> = match links {
            serde_json::Value::Array(items) => items
                .into_iter()
                .enumerate()
                .filter(|(_, link)| filled(link))
                .map(|(index, link)| (index.to_string(), link))
                .collect(),
            serde_json::Value::Object(map) => map.into_iter().filter(|(_, link)| filled(link)).collect(),
            _ => serde_json::Map::new(),
        };

        if !links.is_empty() {
            columns.insert(key, serde_json::Value::Object(links));
        }
    }

    Ok(Value::from_serialize(columns))
}

/// `clean_content($content)`: the Core helper that purifies authored content.
pub fn clean_content(content: Value) -> String {
    let content = if content.is_none() || content.is_undefined() {
        String::new()
    } else {
        content.to_string()
    };

    purify::clean_content(&content)
}
