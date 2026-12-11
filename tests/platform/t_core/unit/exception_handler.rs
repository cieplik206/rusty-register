//! Port of `Core/tests/Unit/ExceptionHandlerTest.php`.
//!
//! `Handler::render($request, $exception)` is `exceptions::render`, over the errors the Laravel
//! exceptions become in Rust: `TokenMismatchException` is the framework's 403 `TokenMismatch`,
//! `TooManyRequestsHttpException` an `abort(429)`, `NotFoundHttpException` an `abort(404)` and a
//! `RuntimeException` a plain error. The CSRF tests at the end send real requests through the
//! `web` group's `PreventRequestForgery`.

use app::support::core::{config, exceptions};
use app::support::translator::trans;
use laravel::axum::body::{Body, to_bytes};
use laravel::axum::http::{StatusCode, header};
use laravel::http::middleware::TokenMismatch;
use laravel::http::{Request, Response};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{form_fields, route};

/// The Core exception handler as it is registered when debug mode is off.
fn production_exception_handler() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

/// A request to the admin login route, as a browser or as a JSON client sends it.
fn admin_login_request(json: bool) -> Request {
    let mut request = laravel::axum::http::Request::builder()
        .method("POST")
        .uri(format!("/{}/login", config::admin_url()));
    if json {
        request = request.header(header::ACCEPT, "application/json");
    }

    Request::from_http(request.body(Body::empty()).expect("the request is valid"))
}

/// The response's status and its JSON body (`getData(true)`).
async fn status_and_data(response: Response) -> (StatusCode, Value) {
    let response = response.into_http();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("the body is readable");

    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

// ============================================================================
// Client Errors Keep Their Status
// ============================================================================

// The framework rejects a CSRF token mismatch with a 403 `TokenMismatch`, which keeps Laravel's
// own response instead of Bagisto's 403 page, and its message for a JSON client.
#[laravel::test(app = production_exception_handler)]
async fn should_answer_a_csrf_token_mismatch_with_the_frameworks_403() {
    let error = laravel::Error::from(TokenMismatch);

    let (status, data) = status_and_data(exceptions::render(&admin_login_request(true), &error)).await;

    assert_eq!(status.as_u16(), 403);
    assert_eq!(data["message"], "CSRF token mismatch.");
    assert_eq!(data["error"], Value::Null);
    assert_eq!(
        exceptions::render(&admin_login_request(false), &error)
            .into_http()
            .status()
            .as_u16(),
        403
    );
}

#[laravel::test(app = production_exception_handler)]
async fn should_still_answer_any_other_403_with_the_403_error() {
    let response = exceptions::render(&admin_login_request(true), &laravel::abort(403));

    let (status, data) = status_and_data(response).await;

    assert_eq!(status.as_u16(), 403);
    assert_eq!(data["error"], trans("admin::app.errors.403.title", &[]));
}

#[laravel::test(app = production_exception_handler)]
async fn should_keep_the_429_of_a_throttled_request() {
    let response = exceptions::render(&admin_login_request(true), &laravel::abort(429));

    assert_eq!(response.into_http().status().as_u16(), 429);
}

// ============================================================================
// Bagisto's Own Error Pages
// ============================================================================

#[laravel::test(app = production_exception_handler)]
async fn should_still_answer_a_missing_page_with_the_404_error() {
    let response = exceptions::render(&admin_login_request(true), &laravel::abort(404));

    let (status, data) = status_and_data(response).await;

    assert_eq!(status.as_u16(), 404);
    assert_eq!(data["error"], trans("admin::app.errors.404.title", &[]));
}

#[laravel::test(app = production_exception_handler)]
async fn should_still_answer_any_other_exception_with_the_500_error() {
    let response = exceptions::render(&admin_login_request(true), &laravel::Error::msg("Something broke."));

    let (status, data) = status_and_data(response).await;

    assert_eq!(status.as_u16(), 500);
    assert_eq!(data["description"], trans("admin::app.errors.500.description", &[]));
}

// ============================================================================
// CSRF Token Mismatch Through The Middleware
// ============================================================================

/// The admin's login fields, which the CSRF check sees before the login does.
fn login_fields() -> Value {
    json!({ "email": "admin@example.com", "password": "admin123" })
}

#[laravel::test(app = production_exception_handler)]
async fn should_reject_a_cross_site_json_request_without_a_token_with_a_marked_403(app: Application) {
    let response = app
        .post(route("admin.session.store"))
        .header("sec-fetch-site", "cross-site")
        .header("accept", "application/json")
        .json(login_fields())
        .await;

    response
        .assert_status(403)
        .assert_header("x-csrf-error", "token-mismatch")
        .assert_json_path("message", "CSRF token mismatch.");
    assert_eq!(response.json()["error"], Value::Null);
}

#[laravel::test(app = production_exception_handler)]
async fn should_reject_a_cross_site_form_without_a_token_with_a_marked_403(app: Application) {
    app.post(route("admin.session.store"))
        .header("sec-fetch-site", "cross-site")
        .form(form_fields(login_fields()))
        .await
        .assert_status(403)
        .assert_header("x-csrf-error", "token-mismatch")
        .assert_see("CSRF token mismatch.")
        .assert_dont_see(&trans("admin::app.errors.403.description", &[]));
}

#[laravel::test(app = production_exception_handler)]
async fn should_reject_a_cross_site_form_with_another_sessions_token(app: Application) {
    let mut fields = login_fields();
    fields["_token"] = json!("not-the-sessions-token");

    app.post(route("admin.session.store"))
        .header("sec-fetch-site", "cross-site")
        .with_session(json!({ "_token": "the-sessions-token" }))
        .form(form_fields(fields))
        .await
        .assert_status(403)
        .assert_header("x-csrf-error", "token-mismatch");
}

#[laravel::test(app = production_exception_handler)]
async fn should_let_a_cross_site_request_with_the_sessions_token_through(app: Application) {
    app.post(route("admin.session.store"))
        .header("sec-fetch-site", "cross-site")
        .header("x-csrf-token", "the-sessions-token")
        .with_session(json!({ "_token": "the-sessions-token" }))
        .form(form_fields(login_fields()))
        .await
        .assert_redirect()
        .assert_header_missing("x-csrf-error");
}

#[laravel::test(app = production_exception_handler)]
async fn should_not_mark_an_authorization_403_as_a_csrf_error(app: Application) {
    app.get(route("shop.appearance.preview"))
        .await
        .assert_status(403)
        .assert_header_missing("x-csrf-error")
        .assert_see(&trans("shop::app.errors.403.title", &[]));
}
