//! A theme section as the storefront's views read it: its columns, its `options` translated for
//! the current locale, and `getTypeInstance()` with the type's `rendersInLayout()` and
//! `sanitize($options)`. View data is plain JSON, so a handler hands the sections in with
//! [`section_data`] and the view wraps them back with `section_objects(sections)`.

use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectRepr, Value, from_args};
use minijinja::{Error, ErrorKind, State};
use serde_json::Map;

use crate::models::theme::{Section, SectionTranslation};
use crate::support::translator;
use crate::theme::section_schema;
use crate::theme::section_types::SectionType;

/// The section's columns with `options`, its translation's in the current locale, else in the
/// fallback one (`$section->options`).
pub fn section_data(section: &Section, translations: &[SectionTranslation]) -> laravel::Result<serde_json::Value> {
    let mut data = serde_json::to_value(section)?;

    let options_in = |locale: &str| {
        translations
            .iter()
            .find(|translation| translation.section_id == section.id && translation.locale == locale)
            .and_then(|translation| translation.options.clone())
    };

    data["options"] = options_in(&translator::locale())
        .or_else(|| options_in(&translator::fallback_locale()))
        .unwrap_or(serde_json::Value::Null);

    Ok(data)
}

/// `section_objects(sections)`: the sections a handler gave as [`section_data`], as objects.
pub fn section_objects(sections: Value) -> Result<Value, Error> {
    let sections: Vec<serde_json::Value> = serde_json::from_value(
        serde_json::to_value(&sections).map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?,
    )
    .unwrap_or_default();

    Ok(Value::from(
        sections
            .into_iter()
            .filter_map(|section| match section {
                serde_json::Value::Object(attributes) => Some(Value::from_object(SectionObject::new(attributes))),
                _ => None,
            })
            .collect::<Vec<_>>(),
    ))
}

#[derive(Debug)]
pub struct SectionObject {
    attributes: Map<String, serde_json::Value>,
    type_instance: Option<Arc<SectionTypeObject>>,
}

impl SectionObject {
    fn new(attributes: Map<String, serde_json::Value>) -> Self {
        let text = |key: &str| {
            attributes
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        };

        let type_instance = section_schema::type_(text("theme_code").as_deref(), text("type").as_deref())
            .map(|instance| Arc::new(SectionTypeObject(instance)));

        Self {
            attributes,
            type_instance,
        }
    }
}

impl Object for SectionObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        self.attributes.get(key.as_str()?).map(Value::from_serialize)
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Values(self.attributes.keys().map(|key| Value::from(key.as_str())).collect())
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, _args: &[Value]) -> Result<Value, Error> {
        match method {
            "getTypeInstance" => Ok(self
                .type_instance
                .clone()
                .map_or(Value::from(()), Value::from_dyn_object)),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("{method}() is not ported for sections"),
            )),
        }
    }
}

/// `$section->getTypeInstance()`.
#[derive(Debug)]
pub struct SectionTypeObject(SectionType);

impl Object for SectionTypeObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "rendersInLayout" => Ok(Value::from(self.0.renders_in_layout())),
            "sanitize" => {
                let (options,): (Value,) = from_args(args)?;
                let options = serde_json::to_value(&options)
                    .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;

                Ok(Value::from_serialize(self.0.sanitize(options)))
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("{method}() is not ported for section types"),
            )),
        }
    }
}
