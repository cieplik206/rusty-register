//! Port of `Webkul\Core\Http\Middleware\PreventRequestsDuringMaintenance` and the parts of
//! Laravel's `PreventRequestsDuringMaintenance` and `MaintenanceModeBypassCookie` it builds on.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::cookie::Cookie;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::Value;

use crate::support::core::config::display;
use crate::support::core::{self, maintenance::excluded_paths};
use crate::support::{maintenance, php};

/// `MaintenanceModeBypassCookie`'s name.
const BYPASS_COOKIE: &str = "laravel_maintenance";

/// Holds back a request while the application is down and the request's channel is under
/// maintenance, letting the excluded paths, the channel's allowed addresses and a holder of the
/// bypass secret through, as Laravel's does.
#[middleware]
pub async fn prevent_requests_during_maintenance(request: Request, next: Next) -> laravel::Result<Response> {
    if !maintenance::active() {
        return Ok(next.run(request).await);
    }

    let data = maintenance::data().await?;
    let path = php_path(request.path());

    if let Some(secret) = data["secret"].as_str()
        && constant_time_eq(secret.as_bytes(), path.as_bytes())
    {
        return bypass_response(secret);
    }

    if has_valid_bypass_cookie(&request, &data) {
        return Ok(next.run(request).await);
    }

    let channel = core::current().current_channel().cloned();

    // `setAllowedIps()`.
    let excluded_ips: Vec<String> = channel
        .as_ref()
        .map(|channel| {
            channel
                .allowed_ips
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .map(|ip| ip.trim().to_owned())
                .collect()
        })
        .unwrap_or_default();

    if excluded_ips.contains(&request.ip().to_string())
        || in_except_array(&request)
        || !channel.is_some_and(|channel| channel.is_maintenance_on)
    {
        return Ok(next.run(request).await);
    }

    if !data["redirect"].is_null() && !request.expects_json() {
        let redirect = display(&data["redirect"]);
        let target = if redirect == "/" {
            redirect
        } else {
            redirect.trim_matches('/').to_owned()
        };

        if path != target {
            return Ok(Redirect::to(laravel::url::to(&target)).into_response());
        }
    }

    let status = data["status"]
        .as_u64()
        .or_else(|| data["status"].as_str().and_then(|status| status.parse().ok()))
        .and_then(|status| u16::try_from(status).ok())
        .unwrap_or(503);

    if !data["template"].is_null() && !request.expects_json() {
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE);

        return Ok(Response::new(display(&data["template"]))
            .with_status(status)
            .with_header("content-type", "text/html; charset=UTF-8")
            .with_headers(headers(&data)));
    }

    // `throw new HttpException($status, 'Service Unavailable', null, $this->getHeaders($data))`.
    let mut error = laravel::abort_with(status, "Service Unavailable");

    for (name, value) in headers(&data) {
        error = error.with_header(name, value);
    }

    Err(error)
}

/// `$request->path()`: the path without its slashes, `/` for the root.
fn php_path(path: &str) -> String {
    let path = php::rawurldecode(path.trim_matches('/'));

    if path.is_empty() { String::from("/") } else { path }
}

/// `bypassResponse($secret)`: home, with a cookie that lets the visitor through for twelve hours.
fn bypass_response(secret: &str) -> laravel::Result<Response> {
    let expires_at = laravel::now().timestamp().as_second() + 12 * 60 * 60;

    let value = STANDARD.encode(
        serde_json::json!({
            "expires_at": expires_at,
            "mac": hmac(secret, &expires_at.to_string()),
        })
        .to_string(),
    );

    Ok(Redirect::to(laravel::url::to("/"))
        .with_cookie(Cookie::new(BYPASS_COOKIE, value).max_age(12.hours()))
        .into_response())
}

/// `hasValidBypassCookie($request, $data)`: `MaintenanceModeBypassCookie::isValid`.
fn has_valid_bypass_cookie(request: &Request, data: &Value) -> bool {
    let (Some(secret), Some(cookie)) = (data["secret"].as_str(), request.cookie(BYPASS_COOKIE)) else {
        return false;
    };

    let Some(payload) = STANDARD
        .decode(cookie.as_bytes())
        .ok()
        .and_then(|json| serde_json::from_slice::<Value>(&json).ok())
    else {
        return false;
    };

    let expires_at = match &payload["expires_at"] {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    };
    let (Some(expires_at), Some(mac)) = (expires_at, payload["mac"].as_str()) else {
        return false;
    };

    constant_time_eq(hmac(secret, &expires_at.to_string()).as_bytes(), mac.as_bytes())
        && expires_at >= laravel::now().timestamp().as_second()
}

/// `inExceptArray($request)`: the request's path matches one of the excluded paths.
fn in_except_array(request: &Request) -> bool {
    let path = php_path(request.path());

    excluded_paths().iter().any(|except| {
        let except = if except == "/" {
            except.as_str()
        } else {
            except.trim_matches('/')
        };

        str_is(except, &path)
    })
}

/// `Str::is($pattern, $value)`: `*` matches anything.
fn str_is(pattern: &str, value: &str) -> bool {
    if pattern == value {
        return true;
    }

    let regex = format!("^{}$", regex::escape(pattern).replace(r"\*", ".*"));

    regex::Regex::new(&regex).is_ok_and(|regex| regex.is_match(value))
}

/// `getHeaders($data)`: `Retry-After` and `Refresh` from the payload.
fn headers(data: &Value) -> Vec<(&'static str, String)> {
    let mut headers = Vec::new();

    if !data["retry"].is_null() {
        headers.push(("retry-after", display(&data["retry"])));
    }

    if !data["refresh"].is_null() {
        headers.push(("refresh", display(&data["refresh"])));
    }

    headers
}

/// `hash_hmac('sha256', $value, $key)`.
fn hmac(key: &str, value: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes());

    hex::encode(ring::hmac::sign(&key, value.as_bytes()))
}

/// `hash_equals`.
fn constant_time_eq(known: &[u8], user: &[u8]) -> bool {
    known.len() == user.len() && known.iter().zip(user).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0
}
