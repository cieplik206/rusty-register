//! Laravel-compatible translations backed by the JSON dump of Bagisto's language files.
//!
//! Keys follow Laravel's conventions: `admin::app.catalog.title` reads the `app` group of the
//! `admin` namespace, `validation.required` reads the root `validation` group, and a key without a
//! group reads the locale's JSON strings. Missing keys fall back to the fallback locale and then to
//! the key itself.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

use serde_json::Value;

const ROOT_NAMESPACE: &str = "_root";

type Catalog = Arc<Value>;

type Catalogs = HashMap<(String, String), Option<Catalog>>;

static CATALOGS: OnceLock<RwLock<Catalogs>> = OnceLock::new();

static JSON_STRINGS: OnceLock<RwLock<HashMap<String, Option<Catalog>>>> = OnceLock::new();

/// Translate `key` for the current locale, replacing `:placeholders` with `replace`.
pub fn trans(key: &str, replace: &[(&str, &str)]) -> String {
    trans_in(key, replace, &locale())
}

/// Translate `key` for `locale`.
pub fn trans_in(key: &str, replace: &[(&str, &str)], locale: &str) -> String {
    match lookup_with_fallback(key, locale) {
        Some(Value::String(line)) => make_replacements(&line, replace),
        Some(Value::Number(number)) => number.to_string(),
        _ => key.to_owned(),
    }
}

/// Return the raw value stored at `key` (a string or a nested group) for `locale`.
pub fn value_in(key: &str, locale: &str) -> Option<Value> {
    lookup_with_fallback(key, locale)
}

/// Whether `key` has a translation in `locale` (without falling back).
pub fn has_in(key: &str, locale: &str) -> bool {
    lookup(key, locale).is_some()
}

/// Translate `key` choosing the plural form for `count`, like Laravel's `trans_choice`.
pub fn trans_choice(key: &str, count: f64, replace: &[(&str, &str)]) -> String {
    trans_choice_in(key, count, replace, &locale())
}

pub fn trans_choice_in(key: &str, count: f64, replace: &[(&str, &str)], locale: &str) -> String {
    let line = match lookup_with_fallback(key, locale) {
        Some(Value::String(line)) => line,
        _ => return key.to_owned(),
    };

    let count_text = format_count(count);
    let mut replace: Vec<(&str, &str)> = replace.to_vec();
    replace.push(("count", &count_text));

    make_replacements(&choose(&line, count, locale), &replace)
}

/// The locale translations use for the current request or command.
pub fn locale() -> String {
    laravel::context::get_hidden::<String>("app.locale").unwrap_or_else(default_locale)
}

/// Switch the locale for the rest of the current request or command.
pub fn set_locale(locale: impl Into<String>) {
    laravel::context::add_hidden("app.locale", locale.into());
}

pub fn default_locale() -> String {
    std::env::var("APP_LOCALE")
        .ok()
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "en".to_owned())
}

pub fn fallback_locale() -> String {
    std::env::var("APP_FALLBACK_LOCALE")
        .ok()
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "en".to_owned())
}

fn lookup_with_fallback(key: &str, locale: &str) -> Option<Value> {
    lookup(key, locale).or_else(|| {
        let fallback = fallback_locale();
        (fallback != locale).then(|| lookup(key, &fallback)).flatten()
    })
}

fn lookup(key: &str, locale: &str) -> Option<Value> {
    let (namespace, rest) = match key.split_once("::") {
        Some((namespace, rest)) => (namespace, rest),
        None => (ROOT_NAMESPACE, key),
    };

    if namespace == ROOT_NAMESPACE
        && let Some(line) = json_strings(locale).and_then(|strings| strings.get(key).cloned())
    {
        return Some(line);
    }

    let (group, item) = match rest.split_once('.') {
        Some((group, item)) => (group, Some(item)),
        None => (rest, None),
    };

    let catalog = catalog(namespace, locale)?;
    let mut value = catalog.get(group)?;

    if let Some(item) = item {
        for segment in item.split('.') {
            value = value.get(segment)?;
        }
    }

    Some(value.clone())
}

fn catalog(namespace: &str, locale: &str) -> Option<Catalog> {
    let cache = CATALOGS.get_or_init(Default::default);
    let key = (namespace.to_owned(), locale.to_owned());

    if let Some(found) = cache.read().expect("translation cache").get(&key) {
        return found.clone();
    }

    let loaded = read_json(lang_path().join(namespace).join(format!("{locale}.json")));
    cache.write().expect("translation cache").insert(key, loaded.clone());

    loaded
}

fn json_strings(locale: &str) -> Option<Catalog> {
    let cache = JSON_STRINGS.get_or_init(Default::default);

    if let Some(found) = cache.read().expect("translation cache").get(locale) {
        return found.clone();
    }

    let loaded = read_json(lang_path().join("_json").join(format!("{locale}.json")));
    cache
        .write()
        .expect("translation cache")
        .insert(locale.to_owned(), loaded.clone());

    loaded
}

fn read_json(path: PathBuf) -> Option<Catalog> {
    let contents = std::fs::read_to_string(path).ok()?;

    serde_json::from_str(&contents).ok().map(Arc::new)
}

fn lang_path() -> PathBuf {
    laravel::config().app.resource_path("lang")
}

/// Replace `:key`, `:Key`, and `:KEY` placeholders, longest keys first like Laravel.
pub fn make_replacements(line: &str, replace: &[(&str, &str)]) -> String {
    if replace.is_empty() {
        return line.to_owned();
    }

    let mut pairs = replace.to_vec();
    pairs.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));

    let mut line = line.to_owned();

    for (key, value) in pairs {
        line = line
            .replace(&format!(":{key}"), value)
            .replace(&format!(":{}", ucfirst(key)), &ucfirst(value))
            .replace(&format!(":{}", key.to_uppercase()), &value.to_uppercase());
    }

    line
}

fn ucfirst(value: &str) -> String {
    let mut chars = value.chars();

    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn format_count(count: f64) -> String {
    if count.fract() == 0.0 {
        format!("{}", count as i64)
    } else {
        count.to_string()
    }
}

/// Laravel's MessageSelector: explicit `{n}` / `[a,b]` ranges first, then the locale's plural rule.
fn choose(line: &str, number: f64, locale: &str) -> String {
    let segments: Vec<&str> = line.split('|').collect();

    if let Some(explicit) = segments.iter().find_map(|segment| extract(segment, number)) {
        return explicit;
    }

    let segments: Vec<String> = segments.iter().map(|segment| strip_conditions(segment)).collect();
    let index = plural_index(locale, number);

    if segments.len() == 1 || index >= segments.len() {
        return segments[0].clone();
    }

    segments[index].clone()
}

fn extract(segment: &str, number: f64) -> Option<String> {
    let segment = segment.trim();
    let close = segment.find(['}', ']'])?;

    if !(segment.starts_with('{') || segment.starts_with('[')) {
        return None;
    }

    let condition = &segment[..=close];
    let value = segment[close + 1..].trim_start().to_owned();

    matches(condition, number).then_some(value)
}

fn matches(condition: &str, number: f64) -> bool {
    let inner = &condition[1..condition.len() - 1];

    if condition.starts_with('{') {
        return inner
            .split(',')
            .any(|value| value.trim() == "*" || value.trim().parse::<f64>().is_ok_and(|v| v == number));
    }

    let Some((from, to)) = inner.split_once(',') else {
        return false;
    };

    let from_ok = from.trim() == "*" || from.trim().parse::<f64>().is_ok_and(|from| number >= from);
    let to_ok = to.trim() == "*" || to.trim().parse::<f64>().is_ok_and(|to| number <= to);

    from_ok && to_ok
}

fn strip_conditions(segment: &str) -> String {
    let trimmed = segment.trim();

    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Some(close) = trimmed.find(['}', ']'])
    {
        return trimmed[close + 1..].trim_start().to_owned();
    }

    segment.to_owned()
}

/// Laravel's `MessageSelector::getPluralIndex` rules.
fn plural_index(locale: &str, number: f64) -> usize {
    let locale = if locale == "pt_BR" { "xbr" } else { locale };
    let short = if locale.len() > 3 {
        locale.split(['_', '-']).next().unwrap_or(locale)
    } else {
        locale
    };
    let n = number.abs();
    let int = n as i64;

    match short {
        "az" | "bo" | "dz" | "id" | "ja" | "jv" | "ka" | "km" | "kn" | "ko" | "ms" | "th" | "tr" | "vi" | "zh" => 0,
        "af" | "bn" | "bg" | "ca" | "da" | "de" | "el" | "en" | "eo" | "es" | "et" | "eu" | "fa" | "fi" | "fo"
        | "fur" | "fy" | "gl" | "gu" | "ha" | "he" | "hu" | "is" | "it" | "ku" | "lb" | "ml" | "mn" | "mr" | "nah"
        | "nb" | "ne" | "nl" | "nn" | "no" | "om" | "or" | "pa" | "pap" | "ps" | "pt" | "so" | "sq" | "sv" | "sw"
        | "ta" | "te" | "tk" | "ur" | "zu" => usize::from(n != 1.0),
        "am" | "bh" | "fil" | "fr" | "gun" | "hi" | "hy" | "ln" | "mg" | "nso" | "xbr" | "ti" | "wa" => {
            usize::from(n > 1.0)
        }
        "be" | "bs" | "hr" | "ru" | "sh" | "sr" | "uk" => {
            if int % 10 == 1 && int % 100 != 11 {
                0
            } else if (2..=4).contains(&(int % 10)) && !(10..20).contains(&(int % 100)) {
                1
            } else {
                2
            }
        }
        "cs" | "sk" => match int {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        "ga" => match int {
            1 => 0,
            2 => 1,
            _ => 2,
        },
        "lt" => {
            if int % 10 == 1 && int % 100 != 11 {
                0
            } else if int % 10 >= 2 && !(10..20).contains(&(int % 100)) {
                1
            } else {
                2
            }
        }
        "sl" => match int % 100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        "mk" => usize::from(int % 10 != 1),
        "mt" => {
            if int == 1 {
                0
            } else if int == 0 || (2..=10).contains(&(int % 100)) {
                1
            } else if (11..20).contains(&(int % 100)) {
                2
            } else {
                3
            }
        }
        "lv" => {
            if int == 0 {
                0
            } else if int % 10 == 1 && int % 100 != 11 {
                1
            } else {
                2
            }
        }
        "pl" => {
            if int == 1 {
                0
            } else if (2..=4).contains(&(int % 10)) && !(12..=14).contains(&(int % 100)) {
                1
            } else {
                2
            }
        }
        "cy" => match int {
            1 => 0,
            2 => 1,
            8 | 11 => 2,
            _ => 3,
        },
        "ro" => {
            if int == 1 {
                0
            } else if int == 0 || (int % 100 > 0 && int % 100 < 20) {
                1
            } else {
                2
            }
        }
        "ar" => match int {
            0 => 0,
            1 => 1,
            2 => 2,
            _ if (3..=10).contains(&(int % 100)) => 3,
            _ if (11..=99).contains(&(int % 100)) => 4,
            _ => 5,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_follow_laravel_casing_rules() {
        assert_eq!(
            make_replacements("Hello :name, :NAME, :Name", &[("name", "jan")]),
            "Hello jan, JAN, Jan"
        );
    }

    #[test]
    fn plural_selection_matches_laravel() {
        assert_eq!(choose("apple|apples", 1.0, "en"), "apple");
        assert_eq!(choose("apple|apples", 2.0, "en"), "apples");
        assert_eq!(choose("{0} none|[1,19] some|[20,*] many", 0.0, "en"), "none");
        assert_eq!(choose("{0} none|[1,19] some|[20,*] many", 25.0, "en"), "many");
        assert_eq!(choose("jabłko|jabłka|jabłek", 5.0, "pl"), "jabłek");
    }
}
