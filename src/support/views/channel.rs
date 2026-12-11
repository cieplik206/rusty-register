//! A channel as templates read it: the `Webkul\Core\Models\Channel` attributes plus its
//! translated attributes, its `logo_url`/`favicon_url` accessors and its `locales()` and
//! `currencies()` relations.

use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectRepr, Value};
use minijinja::{Error, ErrorKind, State};
use serde_json::{Map, json};

use super::storage_url;
use crate::models::core::{Channel, Locale};
use crate::support::core::{self, Core};
use crate::support::translator;

/// The channel with what Eloquent resolves on attribute access: the `$translatedAttributes` of the
/// current locale (falling back to the fallback locale, as Translatable does), and the
/// `getLogoUrlAttribute`/`getFaviconUrlAttribute`/`get*FileNameAttribute` accessors.
pub fn channel_value(core: &Core, channel: &Channel) -> Value {
    let mut value = serde_json::to_value(channel).unwrap_or_default();

    let translation = core
        .channel_translation(channel, &translator::locale())
        .or_else(|| core.channel_translation(channel, &translator::fallback_locale()));

    value["name"] = json!(translation.map(|translation| &translation.name));
    value["description"] = json!(translation.and_then(|translation| translation.description.as_ref()));
    value["maintenance_mode_text"] =
        json!(translation.and_then(|translation| translation.maintenance_mode_text.as_ref()));
    value["logo_alt"] = json!(translation.and_then(|translation| translation.logo_alt.as_ref()));
    // Without a translation, Translatable reads the channel's own column.
    if let Some(translation) = translation {
        value["home_seo"] = json!(translation.home_seo);
    }

    value["logo_url"] = json!(file_url(channel.logo.as_deref()));
    value["favicon_url"] = json!(file_url(channel.favicon.as_deref()));
    value["logo_file_name"] = json!(file_name(channel.logo.as_deref()));
    value["favicon_file_name"] = json!(file_name(channel.favicon.as_deref()));

    let serde_json::Value::Object(attributes) = value else {
        return Value::from(());
    };

    Value::from_object(ChannelObject {
        id: channel.id,
        attributes,
    })
}

#[derive(Debug)]
struct ChannelObject {
    id: u32,
    attributes: Map<String, serde_json::Value>,
}

impl Object for ChannelObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let key = key.as_str()?;

        if let Some(value) = self.attributes.get(key) {
            return Some(Value::from_serialize(value));
        }

        // `$channel->locales` and `$channel->default_locale` load the relation on property access.
        let core = core::try_current()?;
        let channel = core.channel_by_id(self.id)?;

        match key {
            "locales" => Some(locale_rows(core.channel_locales(channel))),
            "default_locale" => Some(Value::from_serialize(core.channel_default_locale(channel))),
            _ => None,
        }
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Values(self.attributes.keys().cloned().map(Value::from).collect())
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, _args: &[Value]) -> Result<Value, Error> {
        let core = core::try_current().ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidOperation,
                "a channel's relations need the core context",
            )
        })?;
        let channel = core
            .channel_by_id(self.id)
            .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, "the channel is gone"))?;

        match method {
            "locales" => Ok(locale_rows(core.channel_locales(channel))),
            "currencies" => Ok(rows(core.channel_currencies(channel))),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("Channel has no method {method}"),
            )),
        }
    }
}

/// The related models of a `belongsToMany`, to query on.
fn rows<T: serde::Serialize>(models: Vec<&T>) -> Value {
    super::relation::relation_value(models.into_iter().map(Value::from_serialize).collect())
}

/// `$channel->locales`, each with its appended `logo_url`.
fn locale_rows(locales: Vec<&Locale>) -> Value {
    super::relation::relation_value(
        locales
            .into_iter()
            .map(|locale| Value::from_serialize(locale.to_array()))
            .collect(),
    )
}

/// `logo_url()`/`favicon_url()`: `Storage::url($path)`, null without a file.
fn file_url(path: Option<&str>) -> Option<String> {
    path.filter(|path| !path.is_empty())
        .map(|path| storage_url(Some(Value::from(path))))
}

/// `pathinfo((string) $path, PATHINFO_FILENAME)`.
fn file_name(path: Option<&str>) -> String {
    let base = path.unwrap_or_default().rsplit('/').next().unwrap_or_default();

    match base.rfind('.') {
        Some(dot) => base[..dot].to_owned(),
        None => base.to_owned(),
    }
}
