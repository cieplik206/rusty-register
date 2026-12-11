//! Port of `packages/Webkul/FPC/src/CacheProfiles/FullPageCacheProfile.php` and
//! `packages/Webkul/FPC/src/FullPageCache.php`: which storefront requests the page cache serves
//! and stores, and for how long.

use serde_json::Value;

use super::response_cache;
use crate::support::core::{self, config};

/// The route middleware alias the page cache is attached to routes with.
pub const MIDDLEWARE: &str = "cache.response";

/// A storefront request as the cache profile sees it: its method and URL, the middleware of the
/// route it matched (`None` before routing), and the signed-in customer, if any.
#[derive(Clone, Debug)]
pub struct StorefrontRequest {
    pub method: String,
    pub url: String,
    pub route_middleware: Option<Vec<String>>,
    pub customer_id: Option<u32>,
}

/// Spatie's `CacheProfile` contract: what the response cache asks the configured profile.
pub trait CacheProfile {
    /// Whether the response cache runs for the request at all.
    fn enabled(&self, request: &StorefrontRequest) -> impl Future<Output = bool> + Send;

    /// How long a response to the request stays cached.
    fn cache_lifetime_in_seconds(&self, request: &StorefrontRequest) -> impl Future<Output = u64> + Send;

    /// Whether the request is one whose response may be cached.
    fn should_cache_request(&self, request: &StorefrontRequest) -> impl Future<Output = bool> + Send;
}

/// Port of `Webkul\FPC\CacheProfiles\FullPageCacheProfile`: Spatie's
/// `CacheAllSuccessfulGetRequests` governed by the admin's Full Page Cache settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct FullPageCacheProfile;

impl FullPageCacheProfile {
    /// Port of `FullPageCacheProfile::setting`: a Full Page Cache setting, `default` when the store
    /// can't be read yet (during installation) or the setting is unset or empty.
    async fn setting(&self, field: &str, default: Value) -> Value {
        let Ok(core) = core::load().await else {
            return default;
        };

        let value = core.config_data(&format!("cache_management.full_page_cache.settings.{field}"));

        match value {
            Value::Null => default,
            Value::String(text) if text.is_empty() => default,
            value => value,
        }
    }

    /// Port of `BaseCacheProfile::useCacheNameSuffix`: the signed-in user's id, empty for a guest.
    pub fn use_cache_name_suffix(&self, request: &StorefrontRequest) -> String {
        request.customer_id.map(|id| id.to_string()).unwrap_or_default()
    }
}

impl CacheProfile for FullPageCacheProfile {
    /// Port of `FullPageCacheProfile::enabled`: off for signed-in customers, else the deployment
    /// switch and the admin setting, on when the setting can't be read.
    async fn enabled(&self, request: &StorefrontRequest) -> bool {
        if !response_cache::enabled() || request.customer_id.is_some() {
            return false;
        }

        config::is_truthy(&self.setting("enabled", Value::Bool(true)).await)
    }

    /// Port of `FullPageCacheProfile::cacheLifetimeInSeconds`: the admin's lifetime in minutes,
    /// else `responsecache.cache.lifetime_in_seconds`.
    async fn cache_lifetime_in_seconds(&self, _request: &StorefrontRequest) -> u64 {
        let minutes = match self.setting("lifetime", Value::from(0)).await {
            Value::Number(number) => number
                .as_i64()
                .or_else(|| number.as_f64().map(|minutes| minutes as i64))
                .unwrap_or_default(),
            Value::String(text) => response_cache::leading_integer(&text),
            Value::Bool(flag) => i64::from(flag),
            _ => 0,
        };

        if minutes > 0 {
            minutes as u64 * 60
        } else {
            response_cache::lifetime_in_seconds()
        }
    }

    /// Port of `Spatie\ResponseCache\CacheProfiles\CacheAllSuccessfulGetRequests::shouldCacheRequest`.
    /// An AJAX request is refused by the middleware, which has its headers; a test or HTTP request
    /// never runs in the console.
    async fn should_cache_request(&self, request: &StorefrontRequest) -> bool {
        request.method.eq_ignore_ascii_case("GET")
    }
}

/// `config('responsecache.cache_profile')`: the type name of the profile driving the page cache.
pub fn configured_profile() -> &'static str {
    let configured = config::get("responsecache.cache_profile")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if configured == "Webkul\\FPC\\CacheProfiles\\FullPageCacheProfile" {
        std::any::type_name::<FullPageCacheProfile>()
    } else {
        configured
    }
}

/// Port of `Webkul\FPC\FullPageCache::willCache`: whether the request's route carries the page
/// cache middleware and the response cache is enabled for it.
pub async fn will_cache(request: &StorefrontRequest) -> bool {
    let Some(middleware) = &request.route_middleware else {
        return false;
    };

    middleware.iter().any(|name| name == MIDDLEWARE) && FullPageCacheProfile.enabled(request).await
}
