//! Method spoofing from a JSON body. Laravel reads `_method` from the request's input source,
//! which is the JSON body for a JSON request, and Bagisto's storefront relies on it: its scripts
//! delete cart and wishlist items with `axios.post(url, { _method: 'DELETE', .. })`. laravel-rust's
//! `SpoofMethods` reads the field from forms and the query string only, so this hands a JSON
//! body's `_method` on to it as the `X-HTTP-Method-Override` header.
//!
//! The same goes for a multipart form whose `_method` comes after its files: `SpoofMethods` peeks
//! only at the fields before the first file, and Bagisto's admin scripts append `_method` to a
//! `FormData` built from a form with file inputs (`formData.append('_method', 'put')`).

use laravel::axum::http::HeaderValue;
use laravel::http::{Method, Next, Request, Response, middleware};

const OVERRIDE: &str = "x-http-method-override";

/// The JSON bodies read here: the small ones Bagisto's scripts send, well under the global body
/// limit, so reading one ahead of its route never refuses it.
const MAX_BODY_BYTES: usize = 64 * 1024;

/// The multipart forms read here: those within the framework's default `LimitUploads`, so reading
/// one ahead of a route that raises its own limit never refuses it.
const MAX_MULTIPART_BYTES: u64 = crate::support::core::facade::MAX_UPLOAD_BYTES;

#[laravel::input]
#[validate(anyone)]
struct SpoofedMethod {
    #[serde(rename = "_method")]
    method: Option<String>,
}

#[middleware]
pub async fn json_method(mut request: Request, next: Next) -> laravel::Result<Response> {
    if spoofable(&request) {
        request.load_input().await?;

        let spoofed: SpoofedMethod = request.parse()?;

        if let Some(value) = spoofed.method.and_then(|method| HeaderValue::from_str(&method).ok()) {
            request.headers_mut().insert(OVERRIDE, value);
        }
    }

    Ok(next.run(request).await)
}

fn spoofable(request: &Request) -> bool {
    let content_type = request.header("content-type").unwrap_or_default();
    let length = request
        .header("content-length")
        .and_then(|length| length.parse::<usize>().ok());

    let readable = if content_type.contains("json") {
        length.is_some_and(|length| length <= MAX_BODY_BYTES)
    } else if content_type.starts_with("multipart/form-data") {
        length.is_some_and(|length| length as u64 <= MAX_MULTIPART_BYTES)
    } else {
        false
    };

    request.method() == Method::POST && request.header(OVERRIDE).is_none() && readable
}
