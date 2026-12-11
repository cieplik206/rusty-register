//! Port of `packages/Webkul/Shop/src/Http/Middleware/CacheResponse.php` (the `cache.response`
//! alias of `ShopServiceProvider`) and of the Spatie `CacheResponse` middleware it extends: a
//! guest's storefront page served from the page cache, or rendered and stored for the next guest.

use std::time::Duration;

use laravel::axum::body::{Body, to_bytes};
use laravel::axum::http::{HeaderName, HeaderValue, StatusCode};
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;
use laravel::session::Session;

use super::cache_profile::{CacheProfile, FullPageCacheProfile, MIDDLEWARE, StorefrontRequest};
use super::replacers::{CsrfTokenReplacer, FlashMessagesReplacer, MiniCartReplacer};
use super::{CacheEntry, CachedPage, response_cache};
use crate::http::auth::customer as customer_auth;
use crate::models::checkout::Cart;
use crate::models::marketing::{SearchTerm, URLRewrite};
use crate::support::{core, php, routes, translator, views};

/// `cache.response`: serves a guest's storefront page from the page cache, or stores the page
/// rendered for them.
#[middleware]
pub async fn cache_response(request: Request, next: Next) -> laravel::Result<Response> {
    let session = request.session().ok().cloned();
    let customer_id = match &session {
        Some(session) => customer_auth::user(session).await?.map(|customer| customer.id),
        None => None,
    };

    let method = request.method().as_str().to_owned();
    let route_name = request
        .current_route()
        .and_then(|route| routes::name_of(&method, route.uri()))
        .map(str::to_owned);

    let storefront = StorefrontRequest {
        method: method.clone(),
        url: request.full_url(),
        route_middleware: Some(vec![MIDDLEWARE.to_owned()]),
        customer_id,
    };

    let profile = FullPageCacheProfile;
    let enabled = profile.enabled(&storefront).await;

    // `FullPageCache::willCache()`, which the views read to write markers instead of the
    // visitor's own mini cart and flashes.
    views::fpc::set_will_cache(enabled);

    if !enabled {
        return Ok(next.run(request).await);
    }

    if route_name.as_deref() == Some("shop.search.index") {
        let query = core::current().query("query");

        if core::current().query("suggest").as_deref() == Some("0") {
            return Ok(next.run(request).await);
        }

        if let Some(query) = query
            && let Some(redirect) = search_term_redirect(&query).await?
        {
            return Ok(redirect);
        }
    }

    if route_name.as_deref() == Some("shop.product_or_category.index")
        && let Some(redirect) = catalog_rewrite_redirect(&request).await?
    {
        return Ok(redirect);
    }

    if route_name.as_deref() == Some("shop.cms.page")
        && let Some(redirect) = page_rewrite_redirect(&request).await?
    {
        return Ok(redirect);
    }

    handle(request, next, &storefront, route_name.as_deref(), session.as_ref()).await
}

/// Port of Spatie's `CacheResponse::handle`, once the profile enabled the cache for the request.
async fn handle(
    request: Request,
    next: Next,
    storefront: &StorefrontRequest,
    route_name: Option<&str>,
    session: Option<&Session>,
) -> laravel::Result<Response> {
    if should_bypass(&request) {
        return Ok(next.run(request).await);
    }

    let cache_key = hash_for(&request, storefront, route_name);

    if let Some(response) = cached_response(&cache_key, session).await {
        return Ok(response);
    }

    let should_cache_request = !request.ajax() && FullPageCacheProfile.should_cache_request(storefront).await;

    let response = next.run(request).await;

    if !should_cache_request || !should_cache_response(&response) {
        return Ok(debug_headers(response, false, &cache_key, None));
    }

    let mut response = response;
    if matches!(route_name, Some("shop.home.index" | "shop.product_or_category.index"))
        && let Some(channel) = core::current().current_channel().map(|c| c.code.clone())
        && let Some(boundary) = crate::blog::next_boundary(&channel)
            .await?
            .and_then(|seconds| laravel::time::Timestamp::from_second(seconds).ok())
    {
        let earliest = response
            .extensions()
            .get::<crate::theme::slide_schedule::CacheUntil>()
            .map_or(boundary, |current| current.0.min(boundary));
        response
            .extensions_mut()
            .insert(crate::theme::slide_schedule::CacheUntil(earliest));
    }
    let (parts, body) = response.into_http().into_parts();
    let bytes = to_bytes(body, usize::MAX).await?;

    if let Ok(text) = std::str::from_utf8(&bytes) {
        let mut page = CachedPage {
            status: parts.status.as_u16(),
            content_type: header_text(&parts.headers, "content-type").unwrap_or_default(),
            body: text.to_owned(),
        };

        let csrf_token = session.map(Session::token);
        CsrfTokenReplacer.prepare_response_to_cache(&mut page, csrf_token.as_deref());

        let status_header = response_cache::debug_header("cache_status_header_name");
        let mut headers: Vec<(String, String)> = parts
            .headers
            .iter()
            .filter(|(name, _)| {
                *name != "set-cookie"
                    && status_header
                        .as_deref()
                        .is_none_or(|status| !name.as_str().eq_ignore_ascii_case(status))
            })
            .filter_map(|(name, value)| Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned())))
            .collect();

        let cached_at = laravel::now().timestamp().as_second();
        if response_cache::debug_enabled()
            && let Some(time_header) = response_cache::debug_header("cache_time_header_name")
        {
            headers.push((time_header, php::date("D, d M Y H:i:s O", &php::now())));
        }

        let mut lifetime = Duration::from_secs(FullPageCacheProfile.cache_lifetime_in_seconds(storefront).await);
        if let Some(boundary) = parts.extensions.get::<crate::theme::slide_schedule::CacheUntil>() {
            let remaining = boundary.0.duration_since(laravel::now().timestamp());
            lifetime = lifetime.min(Duration::from_secs(
                Duration::try_from(remaining).unwrap_or_default().as_secs(),
            ));
        }
        let entry = CacheEntry {
            page,
            headers,
            cached_at,
            valid_until: parts
                .extensions
                .get::<crate::theme::slide_schedule::CacheUntil>()
                .map(|b| b.0),
        };

        if !lifetime.is_zero()
            && let Err(error) = super::put(&cache_key, &entry, lifetime).await
        {
            laravel::report(error);
        }
    }

    let response = Response::from_http(laravel::axum::http::Response::from_parts(parts, Body::from(bytes)));

    Ok(debug_headers(response, false, &cache_key, None))
}

/// Port of Spatie's `CacheResponse::getCachedResponse`: the stored page, its markers replaced for
/// the visitor, or `None` when nothing is stored or it can't be read.
async fn cached_response(cache_key: &str, session: Option<&Session>) -> Option<Response> {
    let entry = match super::cached_entry(cache_key).await {
        Ok(entry) => entry?,
        Err(error) => {
            laravel::report(laravel::Error::msg(format!("Could not serve cached response: {error}")));
            return None;
        }
    };

    let now = laravel::now().timestamp();
    if entry.valid_until.is_some_and(|boundary| boundary <= now) {
        return None;
    }
    let age = (now.as_second() - entry.cached_at).max(0);
    let mut page = entry.page;

    let csrf_token = session.map(Session::token);
    CsrfTokenReplacer.replace_in_cached_response(&mut page, csrf_token.as_deref());
    FlashMessagesReplacer.replace_in_cached_response(&mut page, session);

    let cart = visitor_cart().await;
    MiniCartReplacer.replace_in_cached_response(&mut page, cart.as_ref());

    let mut response =
        Response::new(page.body).with_status(StatusCode::from_u16(page.status).unwrap_or(StatusCode::OK));

    for (name, value) in &entry.headers {
        if let (Ok(name), Ok(value)) = (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(value)) {
            response.headers_mut().insert(name, value);
        }
    }

    Some(debug_headers(response, true, cache_key, Some(age)))
}

/// `Cart::getCart()` with its items, for the mini cart replacer.
async fn visitor_cart() -> Option<Cart> {
    let cart = crate::http::cart::cart().await;
    let mut cart = cart.get_cart().await.ok().flatten()?;

    cart.load(Cart::items).await.ok()?;

    Some(cart)
}

/// Port of `ResponseCache::shouldBypass`: the request carries the configured bypass header.
fn should_bypass(request: &Request) -> bool {
    let Some((name, value)) = response_cache::bypass_header() else {
        return false;
    };

    request.header(name.as_str()) == Some(value.as_str())
}

/// Port of `CacheAllSuccessfulGetRequests::shouldCacheResponse`: a successful or redirecting
/// response of a text or JSON content type.
fn should_cache_response(response: &Response) -> bool {
    let status = response.status();

    if !status.is_success() && !status.is_redirection() {
        return false;
    }

    let content_type = header_text(response.headers(), "content-type").unwrap_or_default();

    content_type.starts_with("text/") || content_type.contains("/json") || content_type.contains("+json")
}

/// Port of Bagisto's `DefaultHasher::getHashFor` for the current request: the search page keeps
/// its `query`, every other page is keyed by its path, in the channel, locale and currency scope
/// with the signed-in customer's id.
fn hash_for(request: &Request, storefront: &StorefrontRequest, route_name: Option<&str>) -> String {
    let core = core::current();

    let mut uri = request.path().to_owned();
    if route_name == Some("shop.search.index")
        && let Some(query) = core.query("query")
    {
        uri = format!("{uri}?query={query}");
    }

    let suffix = format!(
        "{}-{}-{}-{}",
        core.current_channel()
            .map(|channel| channel.code.as_str())
            .unwrap_or_default(),
        core.current_locale()
            .map(|locale| locale.code.as_str())
            .unwrap_or_default(),
        core.current_currency()
            .map(|currency| currency.code.as_str())
            .unwrap_or_default(),
        FullPageCacheProfile.use_cache_name_suffix(storefront),
    );

    super::hash(&request.host(), &uri, request.method().as_str(), &suffix)
}

/// Port of `BaseCacheMiddleware::addDebugHeaders`.
fn debug_headers(mut response: Response, hit: bool, cache_key: &str, age: Option<i64>) -> Response {
    if !response_cache::debug_enabled() {
        return response;
    }

    let mut set = |name: Option<String>, value: String| {
        if let Some(name) = name
            && let (Ok(name), Ok(value)) = (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(&value))
        {
            response.headers_mut().insert(name, value);
        }
    };

    set(
        response_cache::debug_header("cache_status_header_name"),
        if hit { "HIT" } else { "MISS" }.to_owned(),
    );

    if hit && let Some(age) = age {
        set(response_cache::debug_header("cache_age_header_name"), age.to_string());
    }

    if laravel::config().app.debug {
        set(
            response_cache::debug_header("cache_key_header_name"),
            cache_key.to_owned(),
        );
    }

    response
}

/// Bagisto's search term redirect: the search term of the query in the current channel and
/// locale, when it sends shoppers to its own URL.
async fn search_term_redirect(query: &str) -> laravel::Result<Option<Response>> {
    let channel_id = core::current()
        .current_channel()
        .map(|channel| channel.id)
        .unwrap_or_default();

    let search_term = SearchTerm::query()
        .filter(SearchTerm::term.eq(query))
        .filter(SearchTerm::channel_id.eq(channel_id))
        .filter(SearchTerm::locale.eq(translator::locale()))
        .first()
        .await?;

    Ok(search_term
        .and_then(|search_term| search_term.redirect_url)
        .filter(|url| !url.is_empty())
        .map(|url| Redirect::to(laravel::url::to(&url)).into_response()))
}

/// Bagisto's category and product URL rewrites of the requested path.
async fn catalog_rewrite_redirect(request: &Request) -> laravel::Result<Option<Response>> {
    let slug_or_path = routes::urldecode(request.path().trim_matches('/'));

    let category_rewrite = URLRewrite::query()
        .filter(URLRewrite::entity_type.eq("category"))
        .filter(URLRewrite::request_path.eq(slug_or_path.as_str()))
        .filter(URLRewrite::locale.eq(translator::locale()))
        .first()
        .await?;

    if let Some(rewrite) = category_rewrite {
        return Ok(Some(rewrite_redirect(&rewrite)));
    }

    let product_rewrite = URLRewrite::query()
        .filter(URLRewrite::entity_type.eq("product"))
        .filter(URLRewrite::request_path.eq(slug_or_path.as_str()))
        .first()
        .await?;

    Ok(product_rewrite.map(|rewrite| rewrite_redirect(&rewrite)))
}

/// Bagisto's CMS page URL rewrite of the requested page's last segment.
async fn page_rewrite_redirect(request: &Request) -> laravel::Result<Option<Response>> {
    let slug = request.path().rsplit('/').next().unwrap_or_default();

    let rewrite = URLRewrite::query()
        .filter(URLRewrite::entity_type.eq("cms_page"))
        .filter(URLRewrite::request_path.eq(slug))
        .filter(URLRewrite::locale.eq(translator::locale()))
        .first()
        .await?;

    Ok(rewrite.map(|rewrite| rewrite_redirect(&rewrite)))
}

/// `redirect()->to($urlRewrite->target_path, $urlRewrite->redirect_type)`.
fn rewrite_redirect(rewrite: &URLRewrite) -> Response {
    let status = rewrite
        .redirect_type
        .as_deref()
        .and_then(|status| status.parse::<u16>().ok())
        .unwrap_or(302);

    Redirect::to(laravel::url::to(&rewrite.target_path))
        .status(status)
        .into_response()
}

/// A header's value as text.
fn header_text(headers: &laravel::axum::http::HeaderMap, name: &str) -> Option<String> {
    headers.get(name)?.to_str().ok().map(str::to_owned)
}
