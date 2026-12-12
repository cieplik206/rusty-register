//! Bagisto's declarative configuration (`config/*.php`, dumped to `resources/data/config/*.json`)
//! and the system configuration fields of `config('core')`.

use std::collections::HashMap;
use std::sync::{OnceLock, PoisonError, RwLock};

use serde_json::Value;

use crate::config::bagisto::Bagisto;

static FILES: OnceLock<HashMap<String, Value>> = OnceLock::new();

/// The field index of each `config('core')` value seen, by the value's address: the file on disk,
/// and each version an application set at run time (a package adding its section from its
/// provider's `boot`). Both live as long as the process, so an address names one value.
static FIELDS: OnceLock<RwLock<HashMap<usize, &'static HashMap<String, Value>>>> = OnceLock::new();

/// The configuration files an application changed at run time with [`set`], kept in the
/// application's configuration so its requests, commands and tests share them.
#[derive(Debug, Default)]
pub struct Overrides {
    files: RwLock<HashMap<String, &'static Value>>,
}

/// `config($key)` over the dumped Bagisto configuration files, in dot notation.
pub fn get(key: &str) -> Option<&'static Value> {
    let mut segments = key.split('.');
    let file = file(segments.next()?)?;

    segments.try_fold(file, |value, segment| match value {
        Value::Object(map) => map.get(segment),
        Value::Array(items) => segment.parse::<usize>().ok().and_then(|index| items.get(index)),
        _ => None,
    })
}

/// `config()->set($key, $value)`: override a key of the dumped configuration for the rest of
/// the current application (its requests, commands and tests), in dot notation; [`get`] reads the
/// override from then on.
///
/// # Panics
///
/// Panics outside an application.
pub fn set(key: &str, value: Value) {
    let config = laravel::config();
    let overrides = config
        .get::<Overrides>()
        .expect("the application registers the configuration overrides");

    let mut segments = key.split('.');
    let Some(name) = segments.next() else {
        return;
    };
    let path: Vec<&str> = segments.collect();

    let mut files = overrides.files.write().unwrap_or_else(PoisonError::into_inner);
    let mut root = files
        .get(name)
        .copied()
        .or_else(|| files_on_disk().get(name))
        .cloned()
        .unwrap_or(Value::Null);

    set_path(&mut root, &path, value);

    // `get` hands out `'static` references, as the files loaded from disk are: an override lives
    // as long as the process, which only tests and rare admin actions pay for...
    files.insert(name.to_owned(), Box::leak(Box::new(root)));
}

/// Laravel's `Arr::set`: create the intermediate arrays the path needs.
fn set_path(target: &mut Value, path: &[&str], value: Value) {
    let Some((segment, rest)) = path.split_first() else {
        *target = value;
        return;
    };

    if let Value::Array(items) = target
        && let Ok(index) = segment.parse::<usize>()
        && index < items.len()
    {
        set_path(&mut items[index], rest, value);
        return;
    }

    if !target.is_object() {
        let mut map = serde_json::Map::new();
        if let Value::Array(items) = target {
            for (index, item) in items.drain(..).enumerate() {
                map.insert(index.to_string(), item);
            }
        }
        *target = Value::Object(map);
    }

    let map = target.as_object_mut().expect("the target is an object");
    set_path(map.entry((*segment).to_owned()).or_insert(Value::Null), rest, value);
}

/// The configuration file `name`, as the application overrode it, else as it is on disk.
fn file(name: &str) -> Option<&'static Value> {
    let overridden = laravel::context::Context::current().and_then(|_| {
        let config = laravel::config();
        let overrides = config.get::<Overrides>()?;
        let files = overrides.files.read().unwrap_or_else(PoisonError::into_inner);
        files.get(name).copied()
    });

    overridden.or_else(|| files_on_disk().get(name))
}

/// The system configuration field `section.group.subgroup.field`, as declared in `config('core')`.
pub fn field(code: &str) -> Option<&'static Value> {
    fields().get(code)
}

/// The value `getConfigData` falls back to when the store has no row: `config()` at the code
/// without its first segment, else the field's declared default.
pub fn default_value(code: &str) -> Value {
    let declared = || field(code).map(|field| field["default"].clone()).unwrap_or(Value::Null);

    match code.split_once('.') {
        Some((_, rest)) => get(rest).cloned().unwrap_or_else(declared),
        None => declared(),
    }
}

pub fn app_channel() -> String {
    laravel::config().section::<Bagisto>().channel.clone()
}

pub fn app_currency() -> String {
    laravel::config().section::<Bagisto>().currency.clone()
}

pub fn admin_url() -> String {
    laravel::config().section::<Bagisto>().admin_url.clone()
}

/// PHP truthiness: `null`, `false`, `0`, `0.0`, `""`, `"0"` and `[]` are false.
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// How PHP echoes a scalar: `null` and `false` print nothing, `true` prints `1`.
pub fn display(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        other => other.to_string(),
    }
}

fn files_on_disk() -> &'static HashMap<String, Value> {
    FILES.get_or_init(|| {
        let directory = laravel::config().app.resource_path("data/config");
        let mut files = HashMap::new();
        let Ok(entries) = std::fs::read_dir(&directory) else {
            return files;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|stem| stem.to_str()).map(str::to_owned) else {
                continue;
            };
            let contents =
                std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("can't read {}: {error}", path.display()));
            let value = serde_json::from_str(&contents)
                .unwrap_or_else(|error| panic!("invalid JSON in {}: {error}", path.display()));
            files.insert(name, value);
        }

        files
    })
}

/// The fields of `config('core')` as the current application has it: the sections packages added
/// with [`set`] count too, whichever application of the process built an index first.
fn fields() -> &'static HashMap<String, Value> {
    static NONE: OnceLock<HashMap<String, Value>> = OnceLock::new();

    let Some(core @ Value::Array(_)) = get("core") else {
        return NONE.get_or_init(HashMap::new);
    };
    let key = std::ptr::from_ref(core) as usize;
    let cache = FIELDS.get_or_init(RwLock::default);

    if let Some(index) = cache.read().unwrap_or_else(PoisonError::into_inner).get(&key).copied() {
        return index;
    }

    let mut cache = cache.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(index) = cache.get(&key).copied() {
        return index;
    }

    let index: &'static HashMap<String, Value> = Box::leak(Box::new(index_fields(core)));
    cache.insert(key, index);
    index
}

/// `section.group.subgroup.field` to its declaration, for every section of `config('core')`.
fn index_fields(core: &Value) -> HashMap<String, Value> {
    let mut index = HashMap::new();
    let Value::Array(items) = core else {
        return index;
    };

    for item in items {
        let (Some(key), Some(Value::Array(fields))) = (item["key"].as_str(), item.get("fields")) else {
            continue;
        };
        for field in fields {
            if let Some(name) = field["name"].as_str() {
                index.entry(format!("{key}.{name}")).or_insert_with(|| field.clone());
            }
        }
    }

    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn php_truthiness() {
        assert!(!is_truthy(&Value::String("0".into())));
        assert!(!is_truthy(&Value::String(String::new())));
        assert!(is_truthy(&Value::String("0.0".into())));
        assert!(!is_truthy(&serde_json::json!(0)));
        assert!(is_truthy(&serde_json::json!("ltr")));
    }
}
