//! Laravel and PHP helpers that converted templates call: `request()`, `url()`, `auth()`,
//! `date()`, `now()`, `bouncer()`, and filters with PHP's semantics.

use std::sync::Arc;

use laravel::time::ZonedDateTime;
use minijinja::value::{Kwargs, Object, ObjectRepr, Rest, Value, ValueKind, from_args};
use minijinja::{Error, ErrorKind, State};

use super::{display, is_truthy};
use crate::support::core::{self, Core};
use crate::support::{php, theme};
use crate::user::bouncer;

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

fn current_core() -> Result<Arc<Core>, Error> {
    core::try_current().ok_or_else(|| invalid("the request helpers need the core_context middleware"))
}

/// Reads `a.b.c` out of nested maps and lists, as Laravel's `data_get` and `Arr::get` do.
pub fn dot_get(value: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
    let mut current = value;
    for segment in key.split('.') {
        current = match current {
            serde_json::Value::Object(map) => map.get(segment)?,
            serde_json::Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current.clone())
}

fn input_value(map: &serde_json::Map<String, serde_json::Value>, key: Option<&str>, default: Option<Value>) -> Value {
    let found = match key {
        None => Some(serde_json::Value::Object(map.clone())),
        Some(key) => dot_get(&serde_json::Value::Object(map.clone()), key),
    };
    match found {
        Some(serde_json::Value::Null) | None => default.unwrap_or(Value::from(())),
        Some(value) => Value::from_serialize(value),
    }
}

/// `request()->input($key, $default)`.
pub fn request_input(key: Option<&str>, default: Option<Value>) -> Result<Value, Error> {
    let core = current_core()?;
    Ok(input_value(&core.request().input, key, default))
}

/// `request()->query($key, $default)`.
pub fn request_query(key: Option<&str>, default: Option<Value>) -> Result<Value, Error> {
    let core = current_core()?;
    Ok(input_value(&core.request().query, key, default))
}

/// `request()->has($key)`.
pub fn request_has(key: &str) -> Result<bool, Error> {
    let core = current_core()?;
    Ok(dot_get(&serde_json::Value::Object(core.request().input.clone()), key).is_some())
}

/// Laravel's `Str::is`: `*` matches anything.
pub fn wildcard_match(pattern: &str, value: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == value;
    }

    let mut rest = value;
    for (index, part) in parts.iter().enumerate() {
        if index == 0 {
            let Some(stripped) = rest.strip_prefix(part) else {
                return false;
            };
            rest = stripped;
        } else if index == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(found) = rest.find(part) else {
                return false;
            };
            rest = &rest[found + part.len()..];
        }
    }
    true
}

/// `request()->routeIs(..$patterns)`.
pub fn route_is(patterns: Rest<String>) -> Result<bool, Error> {
    let core = current_core()?;
    let Some(name) = core.request().route_name.as_deref() else {
        return Ok(false);
    };
    Ok(patterns.iter().any(|pattern| wildcard_match(pattern, name)))
}

/// `request()->is(..$patterns)`, matched against the path without its leading slash.
pub fn request_is(patterns: Rest<String>) -> Result<bool, Error> {
    let core = current_core()?;
    let path = core.request().path.trim_start_matches('/');
    let path = if path.is_empty() { "/" } else { path };
    Ok(patterns
        .iter()
        .any(|pattern| wildcard_match(pattern.trim_start_matches('/'), path)))
}

pub fn current_route_name() -> Result<Value, Error> {
    Ok(Value::from_serialize(current_core()?.request().route_name.clone()))
}

pub fn url_current() -> Result<String, Error> {
    Ok(current_core()?.request().url.clone())
}

pub fn url_full() -> Result<String, Error> {
    Ok(current_core()?.request().full_url.clone())
}

/// `url()->previous()`: the referer, else the session's previous URL, else the home URL.
pub fn url_previous() -> Result<String, Error> {
    let core = current_core()?;
    Ok(core
        .request()
        .previous_url
        .clone()
        .unwrap_or_else(|| laravel::url::to("/")))
}

/// `request()` itself, for the chained calls that have no helper of their own.
#[derive(Debug)]
pub struct RequestObject;

impl Object for RequestObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let core = current_core()?;
        let request = core.request();
        match method {
            "input" | "get" => {
                let (key, default): (Option<&str>, Option<Value>) = from_args(args)?;
                Ok(input_value(&request.input, key, default))
            }
            "query" => {
                let (key, default): (Option<&str>, Option<Value>) = from_args(args)?;
                Ok(input_value(&request.query, key, default))
            }
            "all" => Ok(Value::from_serialize(&request.input)),
            "has" => {
                let (key,): (&str,) = from_args(args)?;
                Ok(Value::from(request_has(key)?))
            }
            "url" => Ok(Value::from(request.url.clone())),
            "fullUrl" => Ok(Value::from(request.full_url.clone())),
            "path" => Ok(Value::from(match request.path.trim_matches('/') {
                "" => "/".to_owned(),
                path => path.to_owned(),
            })),
            "getHost" => Ok(Value::from(
                request.host.split(':').next().unwrap_or_default().to_owned(),
            )),
            "method" => Ok(Value::from(request.method.clone())),
            "ip" => Ok(Value::from(request.ip.clone())),
            "cookie" => {
                let (name, default): (&str, Option<Value>) = from_args(args)?;
                Ok(request
                    .cookies
                    .get(name)
                    .map(|value| Value::from(value.clone()))
                    .or(default)
                    .unwrap_or(Value::from(())))
            }
            "route" => {
                let (name,): (Option<&str>,) = from_args(args)?;
                match name {
                    Some(name) => Ok(request
                        .route_params
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, value)| Value::from(value.clone()))
                        .unwrap_or(Value::from(()))),
                    None => Err(invalid("request()->route() without a parameter name is not ported")),
                }
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("request()->{method}() is not ported yet"),
            )),
        }
    }
}

/// `auth()->guard($guard)->check()`.
pub fn auth_check(guard: Option<&str>) -> Result<bool, Error> {
    Ok(!auth_user(guard)?.is_none())
}

/// `auth()->guard($guard)->user()`. Customers sign in through the `customer` guard, the default.
pub fn auth_user(guard: Option<&str>) -> Result<Value, Error> {
    let core = current_core()?;
    match guard.unwrap_or("customer") {
        "admin" => Ok(core.admin().map_or(Value::from(()), |admin| {
            // `Admin::toArray()` appends `image_url`.
            let mut array = serde_json::to_value(&*admin).unwrap_or_default();
            array["image_url"] = serde_json::json!(admin.image.as_deref().map(crate::support::storage::url));

            Value::from_serialize(array)
        })),
        "customer" => Ok(super::shop::customer()),
        other => Err(invalid(format!("unknown auth guard [{other}]"))),
    }
}

/// `bouncer()`: the signed-in admin's permissions.
#[derive(Debug)]
pub struct Bouncer;

impl Object for Bouncer {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "hasPermission" => {
                let (permission,): (&str,) = from_args(args)?;
                Ok(Value::from(crate::http::auth::admin::has_permission(
                    current_core()?.admin().as_deref(),
                    permission,
                )))
            }
            "canGrantPermissions" => {
                let (permission_type, permissions): (Option<String>, Option<Value>) = from_args(args)?;
                let permissions = permissions
                    .map(|permissions| serde_json::to_value(&permissions).unwrap_or_default())
                    .filter(|permissions| !permissions.is_null());

                Ok(Value::from(bouncer::can_grant_permissions(
                    bouncer::signed_in_role().as_ref(),
                    permission_type.as_deref(),
                    &bouncer::permission_list(permissions.as_ref()),
                )))
            }
            "getGrantableAclItems" => Ok(Value::from_serialize(bouncer::grantable_acl_items_json())),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("bouncer()->{method}() is not ported yet"),
            )),
        }
    }
}

/// A Carbon instance in templates: `now()->format('Y')`, `Carbon::parse($x)->format(..)`.
#[derive(Debug)]
pub struct Carbon(pub ZonedDateTime);

impl Object for Carbon {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn render(self: &Arc<Self>, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&php::date("Y-m-d H:i:s", &self.0))
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "format" => {
                let (format,): (&str,) = from_args(args)?;
                Ok(Value::from(php::date(format, &self.0)))
            }
            "toDateString" => Ok(Value::from(php::date("Y-m-d", &self.0))),
            "toDateTimeString" => Ok(Value::from(php::date("Y-m-d H:i:s", &self.0))),
            "year" => Ok(Value::from(self.0.year())),
            "timestamp" => Ok(Value::from(self.0.timestamp().as_second())),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("Carbon::{method}() is not ported yet"),
            )),
        }
    }
}

pub fn now() -> Value {
    Value::from_object(Carbon(php::now()))
}

pub fn carbon_parse(value: Value) -> Result<Value, Error> {
    if value.is_none() || value.is_undefined() {
        return Ok(now());
    }
    let text = display(&value);
    php::parse_date(&text)
        .map(|time| Value::from_object(Carbon(time)))
        .ok_or_else(|| invalid(format!("Carbon::parse could not read [{text}]")))
}

/// PHP's `date($format, $timestamp)`.
pub fn date(format: &str, timestamp: Option<i64>) -> Result<String, Error> {
    let time = match timestamp {
        None => php::now(),
        Some(seconds) => laravel::time::Timestamp::from_second(seconds)
            .map_err(|error| invalid(error.to_string()))?
            .in_tz(&php::timezone())
            .map_err(|error| invalid(error.to_string()))?,
    };
    Ok(php::date(format, &time))
}

/// `@class([...])`: string keys are classes kept when their value is truthy, numeric keys hold
/// classes that are always kept.
pub fn class_list(classes: Value) -> Result<String, Error> {
    let mut out = Vec::new();
    match classes.kind() {
        ValueKind::Map => {
            for key in classes.try_iter()? {
                let value = classes.get_item(&key)?;
                if key.as_i64().is_some() {
                    out.push(display(&value));
                } else if is_truthy(&value) {
                    out.push(key.to_string());
                }
            }
        }
        ValueKind::Seq => {
            for value in classes.try_iter()? {
                out.push(display(&value));
            }
        }
        _ => out.push(display(&classes)),
    }
    Ok(out.join(" "))
}

/// `data_get($target, $key, $default)`.
pub fn data_get(target: Value, key: &str, default: Option<Value>) -> Value {
    let json = serde_json::to_value(&target).unwrap_or(serde_json::Value::Null);
    match dot_get(&json, key) {
        Some(serde_json::Value::Null) | None => default.unwrap_or(Value::from(())),
        Some(value) => Value::from_serialize(value),
    }
}

/// `array_merge(..$arrays)`: lists are appended, string keys overwrite.
pub fn array_merge(arrays: Rest<Value>) -> Result<Value, Error> {
    let mut all_lists = true;
    for array in arrays.iter() {
        all_lists &= array.kind() == ValueKind::Seq;
    }

    if all_lists {
        let mut out = Vec::new();
        for array in arrays.iter() {
            out.extend(array.try_iter()?);
        }
        return Ok(Value::from(out));
    }

    let mut out: Vec<(Value, Value)> = Vec::new();
    let mut next = 0i64;
    for array in arrays.iter() {
        if array.kind() == ValueKind::Seq {
            for value in array.try_iter()? {
                out.push((Value::from(next), value));
                next += 1;
            }
            continue;
        }

        for key in array.try_iter()? {
            let value = array.get_item(&key)?;
            if key.as_i64().is_some() {
                out.push((Value::from(next), value));
                next += 1;
            } else if let Some(existing) = out.iter_mut().find(|(existing, _)| *existing == key) {
                existing.1 = value;
            } else {
                out.push((key, value));
            }
        }
    }
    Ok(Value::from_iter(out))
}

/// `http_build_query($data)`.
pub fn http_build_query(data: Value) -> Result<String, Error> {
    match serde_json::to_value(&data).map_err(|error| invalid(error.to_string()))? {
        serde_json::Value::Object(map) => Ok(php::http_build_query(&map)),
        serde_json::Value::Null => Ok(String::new()),
        other => Err(invalid(format!("http_build_query expects an array, got {other}"))),
    }
}

/// `asset($path)`.
pub fn asset_url(path: &str) -> String {
    theme::asset_url(path)
}

pub fn is_admin_request() -> Result<bool, Error> {
    Ok(current_core()?.is_admin_request())
}

/// PHP's `rand($min, $max)`.
pub fn rand(min: Option<i64>, max: Option<i64>) -> i64 {
    use std::hash::{BuildHasher, RandomState};

    let min = min.unwrap_or(0);
    let max = max.unwrap_or(i64::from(i32::MAX));
    let span = u64::try_from(max.saturating_sub(min).saturating_add(1))
        .unwrap_or(1)
        .max(1);
    let random = RandomState::new().hash_one(laravel::now().timestamp().as_nanosecond());
    min + i64::try_from(random % span).unwrap_or(0)
}

/// `max(..)` and `min(..)` over arguments or a single list.
pub fn max(values: Rest<Value>) -> Result<Value, Error> {
    extreme(values, std::cmp::Ordering::Greater)
}

pub fn min(values: Rest<Value>) -> Result<Value, Error> {
    extreme(values, std::cmp::Ordering::Less)
}

fn extreme(values: Rest<Value>, keep: std::cmp::Ordering) -> Result<Value, Error> {
    let values: Vec<Value> = if values.len() == 1 && values[0].kind() == ValueKind::Seq {
        values[0].try_iter()?.collect()
    } else {
        values.0
    };
    let mut best: Option<Value> = None;
    for value in values {
        best = match best {
            Some(current) if value.partial_cmp(&current) != Some(keep) => Some(current),
            _ => Some(value),
        };
    }
    best.ok_or_else(|| invalid("max/min of an empty array"))
}

/// MiniJinja's `range(..)` for the converted `@for ($i = $lower; $i < $upper; $i += $step)` loops,
/// whose bounds PHP compares numerically: a component prop like `count="12"` is a numeric string.
pub fn range(lower: Value, upper: Option<Value>, step: Option<Value>) -> Result<Value, Error> {
    const MAX_ITEMS: i64 = 100_000;

    let (lower, upper) = match upper {
        Some(upper) => (range_bound(&lower)?.floor() as i64, range_bound(&upper)?),
        None => (0, range_bound(&lower)?),
    };
    let upper = upper.ceil() as i64;
    let step = match step {
        Some(step) => range_bound(&step)? as i64,
        None => 1,
    };

    if step == 0 {
        return Err(invalid("range() step must not be zero"));
    }

    let items: Vec<i64> = if step > 0 {
        (lower..upper).step_by(step as usize).collect()
    } else {
        let mut items = Vec::new();
        let mut i = lower;
        while i > upper {
            items.push(i);
            i += step;
        }
        items
    };

    if items.len() as i64 > MAX_ITEMS {
        return Err(invalid("range() has too many elements"));
    }

    Ok(Value::from(items))
}

/// A loop bound as PHP reads it: a number, or a numeric string.
fn range_bound(value: &Value) -> Result<f64, Error> {
    if let Some(text) = value.as_str() {
        return text
            .trim()
            .parse::<f64>()
            .map_err(|_| invalid(format!("range() bound {text:?} is not numeric")));
    }

    f64::try_from(value.clone()).map_err(|_| invalid("range() bounds must be numbers"))
}

// Filters ----------------------------------------------------------------------------------------

/// `foreach ($items as $item)`: a map's values, a list's items, nothing for null.
pub fn php_values(value: Value) -> Result<Value, Error> {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Ok(Value::from(Vec::<Value>::new())),
        ValueKind::Map => {
            let mut out = Vec::new();
            for key in value.try_iter()? {
                out.push(value.get_item(&key)?);
            }
            Ok(Value::from(out))
        }
        _ => Ok(Value::from(value.try_iter()?.collect::<Vec<_>>())),
    }
}

/// `(array) $value`: a map or a list as it is, nothing as an empty list, and any other value as a
/// list holding it.
pub fn php_array(value: Value) -> Value {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Value::from(Vec::<Value>::new()),
        ValueKind::Map | ValueKind::Seq => value,
        _ => Value::from(vec![value]),
    }
}

/// `foreach ($items as $key => $item)`: `(key, item)` pairs, with list indexes as keys.
pub fn php_items(value: Value) -> Result<Value, Error> {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Ok(Value::from(Vec::<Value>::new())),
        ValueKind::Map => {
            let mut out = Vec::new();
            for key in value.try_iter()? {
                let item = value.get_item(&key)?;
                out.push(Value::from(vec![key, item]));
            }
            Ok(Value::from(out))
        }
        _ => Ok(Value::from(
            value
                .try_iter()?
                .enumerate()
                .map(|(index, item)| Value::from(vec![Value::from(index), item]))
                .collect::<Vec<_>>(),
        )),
    }
}

pub fn basename(value: Value) -> String {
    php::basename(&display(&value))
}

pub fn ucfirst(value: Value) -> String {
    php::ucfirst(&display(&value))
}

pub fn ucwords(value: Value) -> String {
    php::ucwords(&display(&value))
}

pub fn nl2br(value: Value) -> String {
    php::nl2br(&display(&value))
}

/// `wordwrap($value, $width = 75, $break = "\n")`.
pub fn wordwrap(value: Value, width: Option<usize>, line_break: Option<&str>) -> String {
    php::wordwrap(&display(&value), width.unwrap_or(75), line_break.unwrap_or("\n"))
}

pub fn striptags(value: Value) -> String {
    php::strip_tags(&display(&value))
}

pub fn addslashes(value: Value) -> String {
    php::addslashes(&display(&value))
}

pub fn stripcslashes(value: Value) -> String {
    php::stripcslashes(&display(&value))
}

pub fn urlencode(value: Value) -> String {
    crate::support::routes::urlencode(&display(&value))
}

pub fn urldecode(value: Value) -> String {
    crate::support::routes::urldecode(&display(&value))
}

/// `Str::limit($value, $limit = 100, $end = '...')`.
pub fn truncate(value: Value, limit: Option<usize>, end: Option<&str>) -> String {
    php::str_limit(&display(&value), limit.unwrap_or(100), end.unwrap_or("..."))
}

/// `number_format($number, $decimals = 0, $decimal = '.', $thousands = ',')`.
pub fn number_format(
    value: Value,
    decimals: Option<usize>,
    decimal: Option<&str>,
    thousands: Option<&str>,
) -> Result<String, Error> {
    let number = match value.as_str() {
        Some(text) => text.trim().parse::<f64>().unwrap_or(0.0),
        None => f64::try_from(value.clone()).unwrap_or(0.0),
    };
    Ok(php::number_format(
        number,
        decimals.unwrap_or(0),
        decimal.unwrap_or("."),
        thousands.unwrap_or(","),
    ))
}

/// The number PHP's arithmetic reads a value as: decimal columns arrive as numeric strings and
/// nullable ones as null, which `+`/`-` in a template would concatenate or reject.
pub fn php_number(value: Value) -> Value {
    if let Some(text) = value.as_str() {
        return Value::from(text.trim().parse::<f64>().unwrap_or(0.0));
    }

    match value.kind() {
        ValueKind::Number => value,
        ValueKind::Bool => Value::from(i64::from(value.is_true())),
        _ => Value::from(0),
    }
}

/// `substr($string, $start, $length)`, counting characters.
pub fn substr(value: Value, start: i64, length: Option<i64>) -> String {
    let chars: Vec<char> = display(&value).chars().collect();
    let len = i64::try_from(chars.len()).unwrap_or(i64::MAX);
    let from = if start < 0 {
        (len + start).max(0)
    } else {
        start.min(len)
    };
    let to = match length {
        None => len,
        Some(length) if length < 0 => (len + length).max(from),
        Some(length) => (from + length).min(len),
    };
    chars[usize::try_from(from).unwrap_or(0)..usize::try_from(to).unwrap_or(0)]
        .iter()
        .collect()
}

pub fn json_decode(value: Value, kwargs: Kwargs) -> Result<Value, Error> {
    kwargs.assert_all_used()?;
    let text = display(&value);
    Ok(serde_json::from_str::<serde_json::Value>(&text)
        .map(Value::from_serialize)
        .unwrap_or(Value::from(())))
}

/// The form component's `$initialErrors`: each field's messages under its dotted key and under
/// the bracketed name its input carries (`items.0.sku` and `items[0][sku]`). PHP encodes an empty
/// array as `[]`.
pub fn bracketed_errors(errors: Value) -> Result<Value, Error> {
    let mut out: Vec<(Value, Value)> = Vec::new();
    if errors.kind() == ValueKind::Map {
        for key in errors.try_iter()? {
            let messages = errors.get_item(&key)?;
            let dotted = key.to_string();
            let mut segments = dotted.split('.');
            let mut bracketed = segments.next().unwrap_or_default().to_owned();
            for segment in segments {
                bracketed.push_str(&format!("[{segment}]"));
            }
            for name in [dotted.clone(), bracketed] {
                if let Some(existing) = out
                    .iter_mut()
                    .find(|(existing, _)| existing.as_str() == Some(name.as_str()))
                {
                    existing.1 = messages.clone();
                } else {
                    out.push((Value::from(name), messages.clone()));
                }
            }
        }
    }
    if out.is_empty() {
        return Ok(Value::from(Vec::<Value>::new()));
    }
    Ok(Value::from_iter(out))
}
