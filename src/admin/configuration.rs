//! Port of `packages/Webkul/Core/src/Repositories/CoreConfigRepository.php`: saving the admin's
//! system configuration, and searching it.

use std::collections::BTreeMap;

use laravel::db;
use laravel::http::UploadedFile;
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::events::{ConfigurationSaved, ConfigurationSaving};
use crate::models::core::CoreConfig;
use crate::support::core;
use crate::support::core::config::{self, display};
use crate::support::core::depends_condition::DependsCondition;
use crate::support::core::repositories::{create_row, delete_row, update_row};
use crate::support::core::sanitizer::{Sanitizer, mime_type};
use crate::support::core::system_config::{Item, ItemField};
use crate::support::{routes, translator::trans};

/// The repository's class, which its `RepositoryEntity*` events name.
const REPOSITORY: &str = "Webkul\\Core\\Repositories\\CoreConfigRepository";

/// `CoreConfig::$fillable`.
const FILLABLE: [&str; 4] = ["code", "value", "channel_code", "locale_code"];

/// The files a configuration form uploads, by the code of the field each was chosen for.
pub type ConfigUploads = BTreeMap<String, UploadedFile>;

/// Port of `Webkul\Core\Repositories\CoreConfigRepository::create`: stores each field of the
/// nested form data (with its `channel` and `locale`) and announces `core.configuration.save.after`.
pub async fn save(data: Value) -> laravel::Result<()> {
    save_with_uploads(data, &ConfigUploads::new()).await
}

/// [`save`], with the files the form uploads (`request()->file($fieldName)`).
pub async fn save_with_uploads(data: Value, uploads: &ConfigUploads) -> laravel::Result<()> {
    ConfigurationSaving.dispatch().await?;

    let core = core::load().await?;

    let mut data = match data {
        Value::Object(data) => data,
        _ => Map::new(),
    };

    let locale = pull(&mut data, "locale").unwrap_or_else(|| core.requested_locale_code());

    let channel = pull(&mut data, "channel").or_else(|| core.requested_channel_code());

    db::transaction(async |_| {
        for (group, field_data) in &data {
            let config_values = flatten_to_config_values(field_data, group);

            for (field_name, value) in &config_values {
                save_value(&config_values, field_name, value, &locale, channel.as_deref(), uploads).await?;
            }
        }

        Ok(())
    })
    .await?;

    ConfigurationSaved.dispatch().await?;

    // The request's `core()` holds the configuration it booted with; what reads it next sees the
    // saved values, as PHP's next `getConfigData` would.
    if core::try_current().is_some() {
        core::refresh().await?;
    }

    Ok(())
}

/// `Arr::pull($data, $key) ?: null`.
fn pull(data: &mut Map<String, Value>, key: &str) -> Option<String> {
    data.remove(key).filter(config::is_truthy).map(|value| display(&value))
}

/// One setting of the form, written over the rows recorded for its scope.
async fn save_value(
    config_values: &Map<String, Value>,
    field_name: &str,
    value: &Value,
    locale: &str,
    channel: Option<&str>,
    uploads: &ConfigUploads,
) -> laravel::Result<()> {
    let field = config::field(field_name);
    let attribute = |key: &str| field.map_or(&Value::Null, |field| &field[key]);

    let condition = DependsCondition::new(attribute("depends").as_str());

    let sibling = format!(
        "{}.{}",
        field_name.rsplit_once('.').map_or(field_name, |(prefix, _)| prefix),
        condition.field_name()
    );

    if !condition.permits(config_values.contains_key(&sibling), config_values.get(&sibling)) {
        return Ok(());
    }

    let channel_based = config::is_truthy(attribute("channel_based"));

    let locale_based = config::is_truthy(attribute("locale_based"));

    let deleting = value.get("delete").is_some_and(|delete| !delete.is_null());

    let mut value = match value {
        Value::Array(items) if !deleting => Value::String(items.iter().map(display).collect::<Vec<_>>().join(",")),
        Value::Object(items) if !deleting => Value::String(items.values().map(display).collect::<Vec<_>>().join(",")),
        other => other.clone(),
    };

    let mut query = CoreConfig::query().filter(CoreConfig::code.eq(field_name));

    if channel_based {
        query = match channel {
            Some(channel) => query.filter(CoreConfig::channel_code.eq(channel.to_owned())),
            None => query.filter(CoreConfig::channel_code.is_null()),
        };
    }

    if locale_based {
        query = query.filter(CoreConfig::locale_code.eq(locale.to_owned()));
    }

    let rows = query.get().await?;

    let upload = uploads.get(field_name);

    if let Some(file) = upload {
        let contents = file.bytes().await?;

        let path = format!("configurations/{}", hash_name(&contents));

        storage::put(&path, contents.clone()).await?;

        if !Sanitizer::new().sanitize_svg(&path, &mime_type(&contents)).await? {
            let mut errors = InvalidInput::new();
            errors.add(field_name, trans("core::app.errors.invalid-svg", &[]));
            return Err(errors.into());
        }

        value = Value::String(path);
    }

    let attributes = || {
        json!({
            "code": field_name,
            "value": display(&value),
            "locale_code": if locale_based { Some(locale) } else { None },
            "channel_code": if channel_based { channel } else { None },
        })
    };

    if rows.is_empty() {
        // An array still holding `delete` is a file field asked to forget a file it never
        // stored: there is no row to delete, and PHP's insert of the array fails.
        if !value.is_array() && !value.is_object() {
            create_row(REPOSITORY, "core_config", &FILLABLE, &attributes()).await?;
        }

        return Ok(());
    }

    for row in rows {
        if upload.is_some() {
            storage::delete(&row.value).await?;
        }

        if deleting {
            if matches!(attribute("type").as_str(), Some("image" | "file")) {
                storage::delete(&row.value).await?;
            }

            delete_row(REPOSITORY, "core_config", u64::from(row.id)).await?;
        } else {
            update_row(REPOSITORY, "core_config", &FILLABLE, &attributes(), u64::from(row.id)).await?;
        }
    }

    Ok(())
}

/// `UploadedFile::hashName()`: forty random characters and the extension of the type the
/// contents are.
fn hash_name(contents: &[u8]) -> String {
    let hash = laravel::str::random(40);

    let extension = infer::get(contents)
        .map(|kind| kind.extension().to_owned())
        .or_else(|| mime_type(contents).contains("svg").then(|| "svg".to_owned()));

    match extension {
        Some(extension) => format!("{hash}.{extension}"),
        None => hash,
    }
}

/// `flattenToConfigValues($formData, $prefix)`: the nested array a configuration form submits,
/// as the value each setting is saved under, keyed by its dotted code.
pub fn flatten_to_config_values(form_data: &Value, prefix: &str) -> Map<String, Value> {
    let mut sections = Vec::new();
    let mut values = Map::new();

    flatten(form_data, prefix, &mut sections, &mut values);

    values
}

fn flatten(form_data: &Value, prefix: &str, sections: &mut Vec<(String, Value)>, values: &mut Map<String, Value>) {
    for (key, value) in entries(form_data) {
        if !is_array(&value) {
            continue;
        }

        let code = format!("{prefix}.{key}");

        match depth_of(&value) {
            depth if depth > 1 => flatten(&value, &code, sections, values),
            _ => match sections.iter_mut().find(|(section, _)| *section == code) {
                Some(section) => section.1 = value,
                None => sections.push((code, value)),
            },
        }
    }

    for (code, fields) in sections.iter() {
        if config::field(code).is_some() {
            values.insert(code.clone(), fields.clone());
            continue;
        }

        for (name, value) in entries(fields) {
            values.insert(format!("{code}.{name}"), value);
        }
    }
}

/// `depthOf($array)`: how many levels of array the array nests, counting itself as the first.
pub fn depth_of(array: &Value) -> usize {
    match entries(array).into_iter().next() {
        Some((_, first)) if is_array(&first) => depth_of(&first) + 1,
        _ => 1,
    }
}

fn is_array(value: &Value) -> bool {
    matches!(value, Value::Array(_) | Value::Object(_))
}

/// A PHP array's entries: a list's by index.
fn entries(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

/// A step of the path a search result is found under: its key and title.
#[derive(Clone)]
struct Step {
    key: String,
    title: String,
}

/// Port of `CoreConfigRepository::search`: every item and field whose title holds the term, below
/// the top level, titled by its path and linked to its page.
pub fn search(items: &[Item], term: &str) -> laravel::Result<Vec<Value>> {
    let mut results = Vec::new();

    search_items(items, term, &[], &mut results)?;

    Ok(results)
}

fn search_items(items: &[Item], term: &str, path: &[Step], results: &mut Vec<Value>) -> laravel::Result<()> {
    for item in items {
        let title = trans(&item.name, &[]);

        record(&title, &item.key, term, path, results)?;

        let mut deeper = path.to_vec();
        deeper.push(Step {
            key: item.key.clone(),
            title,
        });

        if item.children.is_empty() {
            search_fields(&item.fields(), term, &deeper, results)?;
        } else {
            search_items(&item.children, term, &deeper, results)?;
        }
    }

    Ok(())
}

/// The fields of an item without children, which have none of their own to search.
fn search_fields(fields: &[ItemField], term: &str, path: &[Step], results: &mut Vec<Value>) -> laravel::Result<()> {
    for field in fields {
        let title = trans(&field.title, &[]);

        record(&title, "", term, path, results)?;
    }

    Ok(())
}

/// A match is linked to the page of the second step of its path, else to its own key.
fn record(title: &str, key: &str, term: &str, path: &[Step], results: &mut Vec<Value>) -> laravel::Result<()> {
    if path.is_empty() || !title.to_ascii_lowercase().contains(&term.to_ascii_lowercase()) {
        return Ok(());
    }

    let query_param = path.get(1).map_or(key, |step| step.key.as_str());

    let mut titles: Vec<&str> = path.iter().map(|step| step.title.as_str()).collect();
    titles.push(title);

    results.push(json!({
        "title": titles.join(" > "),
        "url": routes::url("admin.configuration.index", vec![query_param.replace('.', "/").into()])?,
    }));

    Ok(())
}
