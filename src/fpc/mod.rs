//! Bagisto's `Webkul\FPC` package: the full page cache, which keeps rendered storefront pages in
//! Spatie's response cache and forgets them when what they show changes.
//!
//! Spatie's `ResponseCache`, its repository and Bagisto's `DefaultHasher` live here; the
//! `cache.response` middleware is [`middleware::cache_response`].
//!
//! Spatie clears the response cache by flushing its whole store (or its tag). The framework's
//! stores have no tags, and the store Bagisto configures (`file`, the application's default store
//! here) also holds sessions' revocations and other caches, so a clear moves the page cache to a
//! new generation of keys instead, as flushing a tag does: the old pages are never read again and
//! expire with their lifetime.

pub mod cache_profile;
pub mod forgets_pages;
pub mod listeners;
pub mod middleware;
pub mod replacers;
pub mod response_cache;

use std::time::Duration;

use laravel::cache::{self, Repository};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use cache_profile::{CacheProfile, FullPageCacheProfile, StorefrontRequest};

/// A request as the page cache keys it: its method and URL, and the cache name suffix Bagisto
/// puts in the `responsecache.cacheNameSuffix` request attribute (the channel, locale and
/// currency scope of the page).
#[derive(Clone, Debug)]
pub struct PageRequest {
    pub method: String,
    pub url: String,
    pub cache_name_suffix: String,
}

/// A response to store in the page cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedPage {
    pub status: u16,
    pub content_type: String,
    pub body: String,
}

/// What the store keeps for a page, as Spatie's `JsonSerializer` writes it: the response with its
/// headers, and when it was cached (the `Bagisto-FPC` debug header Spatie reads the age from).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct CacheEntry {
    pub page: CachedPage,
    pub headers: Vec<(String, String)>,
    pub cached_at: i64,
    #[serde(default)]
    pub valid_until: Option<laravel::time::Timestamp>,
}

/// The key of the generation the page cache keys live under; [`clear`] moves to the next one.
const GENERATION_KEY: &str = "responsecache-generation";

/// How long the generation counter lives: as long as the longest lifetime anyone configures.
const GENERATION_TTL: Duration = Duration::from_secs(10 * 365 * 24 * 60 * 60);

/// `config(['responsecache.enabled' => $enabled, 'responsecache.cache.store' => $store])`:
/// switches the page cache on or off and points it at a cache store.
pub fn configure(enabled: bool, store: &str) {
    response_cache::set_enabled(enabled);
    response_cache::set_store(store);
}

/// `config(['responsecache.enabled' => $enabled])`: switches the page cache on or off, keeping
/// its store.
pub fn enable(enabled: bool) {
    response_cache::set_enabled(enabled);
}

/// Port of `Spatie\ResponseCache\ResponseCache::clear`: forgets every cached page.
pub async fn clear() -> laravel::Result<()> {
    let store = repository()?;

    store.add(GENERATION_KEY, 1i64, GENERATION_TTL).await?;
    store.increment(GENERATION_KEY, 1).await?;

    Ok(())
}

/// Port of `Spatie\ResponseCache\ResponseCache::cacheResponse`: stores the response under the
/// request's key for `lifetime`, or the cache profile's lifetime when `None`.
pub async fn cache_response(
    request: &PageRequest,
    response: CachedPage,
    lifetime: Option<Duration>,
) -> laravel::Result<CachedPage> {
    let lifetime = match lifetime {
        Some(lifetime) => lifetime,
        None => Duration::from_secs(
            FullPageCacheProfile
                .cache_lifetime_in_seconds(&storefront_request(request))
                .await,
        ),
    };

    let entry = CacheEntry {
        page: response.clone(),
        headers: vec![("content-type".to_owned(), response.content_type.clone())],
        cached_at: laravel::now().timestamp().as_second(),
        valid_until: None,
    };

    put(&hash_for(request), &entry, lifetime).await?;

    Ok(response)
}

/// Port of `Spatie\ResponseCache\ResponseCache::hasBeenCached`: whether the page cache is enabled
/// and holds a response under the request's key.
pub async fn has_been_cached(request: &PageRequest) -> laravel::Result<bool> {
    if !response_cache::enabled() {
        return Ok(false);
    }

    let store = repository()?;
    let key = generation_key(&store, &hash_for(request)).await?;

    store.has(&key).await
}

/// Port of `CacheItemSelector::usingSuffix($suffix)->forUrls($urls)->forget()`: forgets the `GET`
/// of each URL in the scope.
pub async fn forget_urls(urls: &[String], cache_name_suffix: &str) -> laravel::Result<()> {
    let store = repository()?;

    for url in urls {
        let request = PageRequest {
            method: "GET".to_owned(),
            url: url.clone(),
            cache_name_suffix: cache_name_suffix.to_owned(),
        };
        let key = generation_key(&store, &hash_for(&request)).await?;

        store.forget(&key).await?;
    }

    Ok(())
}

/// Port of `ResponseCache::getCachedResponseFor`: what the store keeps under the hash.
pub(crate) async fn cached_entry(hash: &str) -> laravel::Result<Option<CacheEntry>> {
    let store = repository()?;
    let key = generation_key(&store, hash).await?;

    store.get::<CacheEntry>(&key).await
}

/// Port of `ResponseCacheRepository::put`.
pub(crate) async fn put(hash: &str, entry: &CacheEntry, lifetime: Duration) -> laravel::Result<()> {
    let store = repository()?;
    let key = generation_key(&store, hash).await?;

    store.put(&key, entry, lifetime).await
}

/// Port of Bagisto's `DefaultHasher::getHashFor` for a request built from a URL, as Spatie's
/// `CacheItemSelector` builds them: no route, so the path alone.
pub fn hash_for(request: &PageRequest) -> String {
    hash(
        &host_of(&request.url),
        &path_of(&request.url),
        &request.method,
        &request.cache_name_suffix,
    )
}

/// Port of Spatie's `DefaultHasher::getHashFor`: the host, the normalized URI, the method and the
/// cache name suffix, hashed (Spatie uses xxh128; the key only has to be stable).
pub(crate) fn hash(host: &str, normalized_uri: &str, method: &str, cache_name_suffix: &str) -> String {
    let key = ["responsecache", host, normalized_uri, method, cache_name_suffix].join("-");

    hex::encode(Md5::digest(key.as_bytes()))
}

/// The key the hash is stored under in the current generation.
async fn generation_key(store: &Repository, hash: &str) -> laravel::Result<String> {
    let generation = store.get::<i64>(GENERATION_KEY).await?.unwrap_or(1);

    let tag = response_cache::tag();
    if tag.is_empty() {
        Ok(format!("responsecache-{generation}-{hash}"))
    } else {
        Ok(format!("responsecache-{tag}-{generation}-{hash}"))
    }
}

/// `Cache::store(config('responsecache.cache.store'))`. Laravel's `array` store is the
/// framework's `memory` store, and its `file` store, which Bagisto configures by default, the
/// application's default store.
pub(crate) fn repository() -> laravel::Result<Repository> {
    match response_cache::store().as_str() {
        "array" => cache::store("memory"),
        "file" => cache::manager().default_store(),
        name => cache::store(name),
    }
}

/// The request the cache profile sees for a page request: a `GET` of no route by a guest.
fn storefront_request(request: &PageRequest) -> StorefrontRequest {
    StorefrontRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        route_middleware: None,
        customer_id: None,
    }
}

/// `$request->getHost()`: the host of the URL, without its port.
pub(crate) fn host_of(url: &str) -> String {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = without_scheme.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);

    if authority.starts_with('[') {
        return authority.split_once(']').map_or(authority, |(host, _)| host).to_owned() + "]";
    }

    authority.split(':').next().unwrap_or_default().to_lowercase()
}

/// `$request->getBaseUrl().$request->getPathInfo()`: the path of the URL, `/` when it has none.
pub(crate) fn path_of(url: &str) -> String {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let without_query = without_scheme.split(['?', '#']).next().unwrap_or_default();
    let path = without_query.find('/').map_or("", |index| &without_query[index..]);

    if path.is_empty() {
        "/".to_owned()
    } else {
        path.to_owned()
    }
}
