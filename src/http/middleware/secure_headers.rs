//! Port of `Webkul\Core\Http\Middleware\SecureHeaders`, which Bagisto appends to the global
//! middleware: the security headers of every response, and the frame policy that only the
//! appearance preview relaxes.

use laravel::axum::http::HeaderValue;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// `SecureHeaders::FRAMABLE`: marks a response the admin may show in a frame of its own. Only a
/// handler can set it, as it lives on the response rather than on anything a visitor sends.
#[derive(Debug, Clone, Copy)]
pub struct Framable;

/// `request()->attributes->set(SecureHeaders::FRAMABLE, true)`, for the response being answered.
pub fn framable(mut response: Response) -> Response {
    response.extensions_mut().insert(Framable);

    response
}

/// `SecureHeaders::handle` and `setHeaders`.
#[middleware]
pub async fn secure_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;

    let framable = response.extensions_mut().remove::<Framable>().is_some();

    let headers = response.headers_mut();

    // Private storefronts can suppress the referrer altogether. A handler cannot
    // use a weaker policy to override the default protections of other routes.
    if !headers
        .get("referrer-policy")
        .is_some_and(|value| value == "no-referrer")
    {
        headers.insert(
            "referrer-policy",
            HeaderValue::from_static("no-referrer-when-downgrade"),
        );
    }
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("x-xss-protection", "1; mode=block"),
        ("strict-transport-security", "max-age=31536000; includeSubDomains"),
        ("x-built-with", "Bagisto"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }

    if framable {
        headers.remove("x-frame-options");

        headers.insert(
            "content-security-policy",
            HeaderValue::from_static("frame-ancestors 'self'"),
        );

        return response;
    }

    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));

    response
}
