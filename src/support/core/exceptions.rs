//! Port of `Webkul\Core\Exceptions\Handler`: Bagisto's own error pages and JSON errors, which keep
//! the status of client errors such as a throttled request (429).
//!
//! A CSRF token mismatch is the framework's `403 TokenMismatch` with its `X-CSRF-Error:
//! token-mismatch` header. It keeps Laravel's own response rather than Bagisto's 403 page, which
//! tells the visitor they lack permission.
//!
//! An unauthenticated request never reaches here as an error: the admin and customer
//! authentication middleware redirect guests to their login pages (and answer JSON with 401)
//! themselves, which is what `handleAuthenticationException` does in Bagisto.

use laravel::axum::http::{StatusCode, header};
use laravel::http::middleware::TokenMismatch;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::support::translator::trans;

/// The statuses Bagisto answers with an error page of its own.
pub const ERROR_PAGE_STATUSES: [u16; 4] = [401, 403, 404, 503];

/// `Handler::render($request, $exception)`: Bagisto's rendering once debug mode is off, and
/// Laravel's own otherwise.
pub fn render(request: &Request, error: &laravel::Error) -> Response {
    rendered(request, error).unwrap_or_else(|| error.clone().into_response())
}

/// The error handler's `respond` callback: every error response Bagisto renders itself replaces
/// the one Laravel rendered.
pub fn respond(response: Response, error: &laravel::Error, request: &Request) -> Response {
    let Some(mut rendered) = rendered(request, error) else {
        return response;
    };

    // `$exception->getHeaders()`, which Laravel already put on its response: maintenance's
    // `Retry-After` and `Refresh`, a throttle's `Retry-After`.
    let mut kept = vec![header::CONTENT_TYPE, header::CONTENT_LENGTH, header::TRANSFER_ENCODING];
    kept.extend(rendered.headers().keys().cloned());

    for (name, value) in response.headers() {
        if !kept.contains(name) {
            rendered.headers_mut().append(name.clone(), value.clone());
        }
    }

    rendered
}

/// Bagisto's response to `error`, or `None` where Laravel renders it: in debug mode, a failed
/// validation, and a client error without a page of its own requested by a browser.
fn rendered(request: &Request, error: &laravel::Error) -> Option<Response> {
    let debug = super::config::get("app.debug").map_or(laravel::config().app.debug, super::config::is_truthy);

    if debug || error.is::<InvalidInput>() {
        return None;
    }

    let namespace = if super::is_admin_request(request) {
        "admin"
    } else {
        "shop"
    };

    let status = error.status().as_u16();
    let has_error_page = ERROR_PAGE_STATUSES.contains(&status) && !error.is::<TokenMismatch>();

    if (400..500).contains(&status) && !has_error_page {
        if !request.wants_json() {
            return None;
        }

        return Some((error.status(), Json(json!({ "message": message(error) }))).into_response());
    }

    let error_code = if ERROR_PAGE_STATUSES.contains(&status) {
        status
    } else {
        500
    };

    let status = StatusCode::from_u16(error_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

    if request.wants_json() {
        let body = json!({
            "error": trans(&format!("{namespace}::app.errors.{error_code}.title"), &[]),
            "description": trans(&format!("{namespace}::app.errors.{error_code}.description"), &[]),
        });

        return Some((status, Json(body)).into_response());
    }

    // The admin panel's error page is an Inertia page, on every route that runs the panel's
    // middleware (an unmatched URL under the panel's prefix included, see `routes::web`).
    if namespace == "admin"
        && let Some(inertia) = request.inertia()
    {
        let page = inertia.render(
            crate::admin_ui::component("admin.errors.index"),
            json!({ "errorCode": error_code }),
        );
        return Some((status, page).into_response());
    }

    // An admin request the panel's middleware never saw (the application in maintenance, say):
    // the panel's error page without the panel around it.
    if namespace == "admin" {
        let title = crate::support::php::e(&trans(&format!("admin::app.errors.{error_code}.title"), &[]));
        let description = crate::support::php::e(&trans(&format!("admin::app.errors.{error_code}.description"), &[]));
        let html = format!(
            "<!DOCTYPE html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
             content=\"width=device-width, initial-scale=1\"><title>{title}</title></head><body style=\"font-family: \
             system-ui, sans-serif; display: grid; place-items: center; min-height: 100vh; margin: 0\"><main \
             style=\"max-width: 32rem; padding: 1rem; text-align: center\"><p style=\"font-size: 3rem; margin: 0\">\
             {error_code}</p><h1>{title}</h1><p>{description}</p></main></body></html>",
            lang = crate::support::php::e(&crate::support::translator::locale()),
        );

        return Some((status, laravel::axum::response::Html(html)).into_response());
    }

    let mut view_path = format!("{namespace}.errors.{error_code}");

    if !laravel::view::exists(&crate::support::views::resolve_shop_view(&view_path)) {
        view_path = format!("{namespace}.errors.index");
    }

    Some(
        crate::support::views::composed(&view_path, data! { errorCode => error_code })
            .with_status(status)
            .into_response(),
    )
}

/// `$exception->getMessage()`: the message of the error that set the status, without the context
/// added to it for the logs. The error displays as its contexts and that message joined with `: `,
/// so it is the link of the chain that completes the display.
fn message(error: &laravel::Error) -> String {
    let display = error.to_string();
    let mut shown = String::new();

    for link in error.chain() {
        let link = link.to_string();
        let candidate = if shown.is_empty() {
            link.clone()
        } else {
            format!("{shown}: {link}")
        };

        if candidate == display {
            return link;
        }

        shown = candidate;
    }

    display
}
