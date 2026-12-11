use laravel::http::{Next, Request, Response, middleware};
use serde_json::{Map, Value};

use super::RequestInfo;
use crate::http::auth;
use crate::support::routes;

/// The cookies Bagisto's templates read.
const TEMPLATE_COOKIES: &[&str] = &["dark_mode", "sidebar_collapsed", "email-for-resend", "enable-resend"];

/// Loads the request's `core()` snapshot: the store's channels, locales, currencies and
/// configuration, and what Blade's `request()`, `url()` and `auth()` helpers read.
#[middleware]
pub async fn core_context(mut request: Request, next: Next) -> laravel::Result<Response> {
    request.load_input().await?;
    let body: Map<String, Value> = request.parse().unwrap_or_default();

    let full_url = request.full_url();
    let query = full_url
        .split_once('?')
        .map(|(_, query)| routes::parse_query(query))
        .unwrap_or_default();

    // `request()->input()`: the body, with the query string's keys it lacks.
    let mut input = query.clone();
    input.extend(body);

    let method = request.method().as_str().to_owned();
    let route_name = request
        .current_route()
        .and_then(|route| routes::name_of(&method, route.uri()))
        .map(str::to_owned);

    let route_params = request
        .current_route()
        .map(|route| route.params().to_vec())
        .unwrap_or_default();
    let cookies = TEMPLATE_COOKIES
        .iter()
        .filter_map(|name| request.cookie(name).map(|value| ((*name).to_owned(), value)))
        .collect();

    let session = request.session().ok();
    let info = RequestInfo {
        host: request
            .origin()
            .split_once("://")
            .map(|(_, host)| host.to_owned())
            .unwrap_or_default(),
        path: request.path().to_owned(),
        method,
        url: request.url(),
        full_url,
        previous_url: session.and_then(|session| session.previous_url()),
        route_name,
        route_params,
        ip: request.ip().to_string(),
        cookies,
        input,
        query,
        ..RequestInfo::default()
    };

    let core = super::boot(info).await?;

    if let Some(session) = session {
        core.set_admin(auth::admin::user(session).await?);
    }

    Ok(next.run(request).await)
}
