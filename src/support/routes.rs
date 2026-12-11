//! Bagisto's named routes. laravel-rust links routes by handler; Bagisto templates, redirects and
//! tests link by name (`admin.session.create`), so the port keeps the original name table.

use crate::routes::names::NAMED_ROUTES;

/// A route parameter, given positionally or by name.
pub enum Param {
    Positional(String),
    Named(String, String),
}

impl<T: ToString> From<T> for Param {
    fn from(value: T) -> Self {
        Param::Positional(value.to_string())
    }
}

/// The URI pattern of a named route.
pub fn uri(name: &str) -> Option<&'static str> {
    NAMED_ROUTES
        .iter()
        .find(|(route, _, _)| *route == name)
        .map(|(_, _, uri)| *uri)
}

/// The name of the route with this method and URI pattern (`/admin/login`), as the router
/// reports the matched route.
pub fn name_of(method: &str, uri: &str) -> Option<&'static str> {
    let method = if method == "HEAD" { "GET" } else { method };
    let canonical = canonical_admin_uri(uri);
    let uri = canonical.as_deref().unwrap_or(uri);
    NAMED_ROUTES
        .iter()
        .find(|(_, methods, pattern)| same_pattern(pattern, uri) && methods.split('|').any(|m| m == method))
        .map(|(name, _, _)| *name)
}

/// `{id}` and `{id?}` placeholders match whatever the router calls them.
fn same_pattern(ours: &str, theirs: &str) -> bool {
    let normalize = |pattern: &str| -> Vec<String> {
        pattern
            .trim_matches('/')
            .split('/')
            .map(|segment| {
                if segment.starts_with('{') {
                    String::from("{}")
                } else {
                    segment.to_owned()
                }
            })
            .collect()
    };
    normalize(ours) == normalize(theirs)
}

/// A query string as PHP parses it into `$_GET`: `a=1&b[]=2&c[d][0]=3`.
pub fn parse_query(query: &str) -> serde_json::Map<String, serde_json::Value> {
    use serde_json::{Map, Value};

    /// Sets `value` under the bracketed `keys` below `target`, `[]` appending to a list.
    fn insert(target: &mut Value, keys: &[&str], value: Value) {
        let Some((key, rest)) = keys.split_first() else {
            *target = value;
            return;
        };

        if key.is_empty() {
            if !matches!(target, Value::Array(_) | Value::Object(_)) {
                *target = Value::Array(Vec::new());
            }
            match target {
                Value::Array(items) => {
                    items.push(Value::Null);
                    let last = items.len() - 1;
                    insert(&mut items[last], rest, value);
                }
                Value::Object(map) => {
                    let next = map
                        .keys()
                        .filter_map(|key| key.parse::<usize>().ok())
                        .max()
                        .map_or(0, |max| max + 1);
                    insert(map.entry(next.to_string()).or_insert(Value::Null), rest, value);
                }
                _ => {}
            }
            return;
        }

        if !matches!(target, Value::Object(_)) {
            let previous = std::mem::take(target);
            let mut map = Map::new();
            if let Value::Array(items) = previous {
                for (index, item) in items.into_iter().enumerate() {
                    map.insert(index.to_string(), item);
                }
            }
            *target = Value::Object(map);
        }
        if let Value::Object(map) = target {
            insert(map.entry((*key).to_owned()).or_insert(Value::Null), rest, value);
        }
    }

    let mut out = Value::Object(Map::new());
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = urldecode(key);
        let value = Value::String(urldecode(value));

        let mut keys = Vec::new();
        match key.find('[') {
            Some(index) if index > 0 && key.ends_with(']') => {
                keys.push(&key[..index]);
                keys.extend(key[index + 1..key.len() - 1].split("]["));
            }
            _ => keys.push(key.as_str()),
        }

        insert(&mut out, &keys, value);
    }

    /// A PHP array keyed `0..n` in order is a list.
    fn normalize(value: Value) -> Value {
        match value {
            Value::Object(map) => {
                let mut indexes: Vec<usize> = map.keys().filter_map(|key| key.parse().ok()).collect();
                indexes.sort_unstable();
                let is_list = indexes.len() == map.len() && indexes.iter().enumerate().all(|(at, index)| at == *index);

                if is_list {
                    let mut map = map;
                    Value::Array(
                        (0..indexes.len())
                            .filter_map(|index| map.remove(&index.to_string()))
                            .map(normalize)
                            .collect(),
                    )
                } else {
                    Value::Object(map.into_iter().map(|(key, value)| (key, normalize(value))).collect())
                }
            }
            Value::Array(items) => Value::Array(items.into_iter().map(normalize).collect()),
            other => other,
        }
    }

    match out {
        Value::Object(map) => map.into_iter().map(|(key, value)| (key, normalize(value))).collect(),
        _ => Map::new(),
    }
}

/// PHP's `urldecode`: `+` is a space and `%XX` a byte.
pub fn urldecode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
                match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                    Some(byte) => {
                        out.push(byte);
                        index += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The methods (`GET|HEAD`) and URI pattern of a named route.
pub fn methods_and_uri(name: &str) -> Option<(&'static str, &'static str)> {
    NAMED_ROUTES
        .iter()
        .find(|(route, _, _)| *route == name)
        .map(|(_, methods, uri)| (*methods, *uri))
}

/// `redirect()->route($name)`.
pub fn redirect(name: &str) -> laravel::Result<laravel::http::Redirect> {
    Ok(laravel::http::Redirect::to(url(name, vec![])?))
}

/// `URL::temporarySignedRoute($name, $expiration, $parameters)`: the absolute URL of a named
/// route carrying an `expires` time and a `signature` that `ValidateSignature` accepts until then.
pub fn temporary_signed_url(
    name: &str,
    expiration: laravel::time::Timestamp,
    params: Vec<Param>,
) -> laravel::Result<String> {
    let mut positional = Vec::new();
    let mut named = Vec::new();

    for param in params {
        match param {
            Param::Positional(value) => positional.push(value),
            Param::Named(key, value) => named.push((key, value)),
        }
    }

    // `ensureSignedRouteParametersAreNotReserved`.
    if let Some((key, _)) = named.iter().find(|(key, _)| key == "signature" || key == "expires") {
        return Err(laravel::Error::msg(format!(
            "'{}' is a reserved parameter when generating signed routes. Please rename your route parameter.",
            if key == "signature" { "Signature" } else { "Expires" }
        )));
    }

    // `$parameters + ['expires' => $this->availableAt($expiration)]`, then `ksort($parameters)`.
    named.push(("expires".to_owned(), expiration.as_second().to_string()));
    named.sort_by(|(a, _), (b, _)| a.cmp(b));

    let params = positional
        .into_iter()
        .map(Param::Positional)
        .chain(named.into_iter().map(|(key, value)| Param::Named(key, value)))
        .collect();

    let unsigned = url(name, params)?;
    let signature = signature_of(&unsigned)?;
    let separator = if unsigned.contains('?') { '&' } else { '?' };

    Ok(format!("{unsigned}{separator}signature={signature}"))
}

/// `hash_hmac('sha256', $url, config('app.key'))`, over the URL as `ValidateSignature` rebuilds it
/// from the request: a lowercase origin without its default port, the path without a trailing
/// slash, then the query.
fn signature_of(url: &str) -> laravel::Result<String> {
    let key = laravel::config()
        .app
        .key
        .clone()
        .filter(|key| !key.is_empty())
        .ok_or_else(|| laravel::Error::msg("URLs can't be signed without an `APP_KEY`."))?;

    let (address, query) = url
        .split_once('?')
        .map_or((url, None), |(address, query)| (address, Some(query)));
    let path_start = address
        .find("://")
        .and_then(|scheme| address[scheme + 3..].find('/').map(|slash| scheme + 3 + slash))
        .unwrap_or(address.len());
    let (origin, path) = address.split_at(path_start);

    let origin = origin.to_ascii_lowercase();
    let origin = origin
        .strip_suffix(":80")
        .filter(|origin| origin.starts_with("http://"))
        .or_else(|| {
            origin
                .strip_suffix(":443")
                .filter(|origin| origin.starts_with("https://"))
        })
        .unwrap_or(&origin);

    let mut payload = format!("{origin}{path}").trim_end_matches('/').to_owned();
    if let Some(query) = query.filter(|query| !query.is_empty()) {
        payload.push('?');
        payload.push_str(query);
    }

    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes());

    Ok(hex::encode(ring::hmac::sign(&key, payload.as_bytes())))
}

/// Whether a route with this name exists.
pub fn has(name: &str) -> bool {
    uri(name).is_some()
}

/// The absolute URL of a named route, like Laravel's `route()`.
///
/// Positional parameters fill placeholders in order; named parameters fill their placeholder or are
/// appended to the query string.
pub fn url(name: &str, params: Vec<Param>) -> laravel::Result<String> {
    Ok(laravel::url::to(&path(name, params)?))
}

/// The admin panel's prefix when it isn't the default `admin` (`config('app.admin_url')`).
///
/// The route table spells admin routes under `/admin`, as Bagisto's `route:list` does; a panel
/// served under another prefix rewrites them on the way out (URLs) and on the way in (the name
/// of a matched route).
fn custom_admin_prefix() -> Option<String> {
    // Outside the application (a unit test) there is no configuration: the default prefix.
    laravel::context::Context::current()?;
    let prefix = crate::support::core::config::admin_url();
    let prefix = prefix.trim_matches('/');
    (prefix != "admin").then(|| prefix.to_owned())
}

/// Whether `url` is one of the panel's: what Bagisto's sign-in screens ask before sending the
/// admin back to it (`str_contains($previous, 'admin')`). A panel under a custom prefix
/// (`APP_ADMIN_URL`) has no `admin` in its URLs, so a URL under the configured prefix counts too.
#[must_use]
pub fn is_panel_url(url: &str) -> bool {
    if url.contains("admin") {
        return true;
    }
    let prefix = with_admin_prefix("/admin");
    if prefix == "/" {
        return true;
    }
    let path = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest.find('/').map_or("", |slash| &rest[slash..]));
    path == prefix || path.starts_with(&format!("{prefix}/")) || path.starts_with(&format!("{prefix}?"))
}

/// `/admin/...`, rewritten under the configured admin prefix.
pub fn with_admin_prefix(path: &str) -> String {
    let Some(prefix) = custom_admin_prefix() else {
        return path.to_owned();
    };
    match path.strip_prefix("/admin") {
        Some(rest) if rest.is_empty() || rest.starts_with('/') || rest.starts_with('?') => {
            if prefix.is_empty() {
                if rest.is_empty() {
                    "/".to_owned()
                } else {
                    rest.to_owned()
                }
            } else {
                format!("/{prefix}{rest}")
            }
        }
        _ => path.to_owned(),
    }
}

/// A matched URI pattern under the configured admin prefix, spelled under `/admin` as the route
/// table has it. `None` when there's nothing to rewrite.
fn canonical_admin_uri(uri: &str) -> Option<String> {
    let prefix = custom_admin_prefix()?;
    if prefix.is_empty() {
        return None;
    }
    let rest = uri.strip_prefix(&format!("/{prefix}"))?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("/admin{rest}"))
}

/// The path (without scheme and host) of a named route.
pub fn path(name: &str, params: Vec<Param>) -> laravel::Result<String> {
    let path = table_path(name, params)?;
    if name.starts_with("admin.") {
        return Ok(with_admin_prefix(&path));
    }
    Ok(path)
}

fn table_path(name: &str, params: Vec<Param>) -> laravel::Result<String> {
    let pattern = uri(name).ok_or_else(|| laravel::Error::msg(format!("Route [{name}] not defined.")))?;

    let mut positional = Vec::new();
    let mut named = Vec::new();

    for param in params {
        match param {
            Param::Positional(value) => positional.push(value),
            Param::Named(key, value) => named.push((key, value)),
        }
    }

    let mut positional = positional.into_iter();
    let mut path = String::new();
    let mut rest = pattern;

    while let Some(open) = rest.find('{') {
        let close = rest[open..].find('}').map(|i| open + i).unwrap_or(rest.len() - 1);
        let placeholder = &rest[open + 1..close];
        let optional = placeholder.ends_with('?');
        let key = placeholder.trim_end_matches('?');

        path.push_str(&rest[..open]);

        let value = named
            .iter()
            .position(|(name, _)| name == key)
            .map(|index| named.remove(index).1)
            .or_else(|| positional.next());

        match value {
            Some(value) => path.push_str(&encode_segment(&value)),
            None if optional => {
                if path.ends_with('/') && path.len() > 1 {
                    path.pop();
                }
            }
            None => {
                return Err(laravel::Error::msg(format!(
                    "Missing required parameter for [Route: {name}] [URI: {pattern}] [Missing parameter: {key}]."
                )));
            }
        }

        rest = &rest[close + 1..];
    }

    path.push_str(rest);

    let mut query: Vec<(String, String)> = named;
    query.extend(positional.enumerate().map(|(index, value)| (index.to_string(), value)));

    if !query.is_empty() {
        let encoded: Vec<String> = query
            .iter()
            .map(|(key, value)| format!("{}={}", urlencode(key), urlencode(value)))
            .collect();
        path.push('?');
        path.push_str(&encoded.join("&"));
    }

    Ok(path)
}

fn encode_segment(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b'@' | b':' | b'+' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// PHP's `urlencode`.
pub fn urlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            b' ' => "+".to_owned(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_filled_in_order_and_by_name() {
        assert_eq!(path("admin.session.create", vec![]).unwrap(), "/admin/login");
        assert_eq!(
            path("admin.appearance.sections.fields", vec![Param::from(5)]).unwrap(),
            "/admin/appearance/sections/5/fields"
        );
        assert_eq!(
            path("admin.session.create", vec![Param::Named("a".into(), "b c".into())]).unwrap(),
            "/admin/login?a=b+c"
        );
    }
}
