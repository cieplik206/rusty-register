//! Port of `Laravel\Sanctum\Http\Controllers\CsrfCookieController`, which Bagisto's Sanctum
//! dependency registers as `sanctum.csrf-cookie`.

use laravel::prelude::*;

/// `sanctum.csrf-cookie`: an empty answer, for JSON and HTML alike, that the `web` group's
/// `PreventRequestForgery` sends the `XSRF-TOKEN` cookie with.
pub async fn show() -> StatusCode {
    StatusCode::NO_CONTENT
}
