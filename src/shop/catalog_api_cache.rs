//! Port of `packages/Webkul/Shop/src/Helpers/CatalogApiCache.php`: the cache of the storefront's
//! catalog API responses, invalidated by bumping a catalog version.

use std::future::Future;
use std::time::Duration;

use laravel::cache;
use md5::{Digest, Md5};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::models::customer::Customer;
use crate::support::{core, php};

/// The catalog API cache as a request resolves it: whether a customer is signed in through the
/// `customer` guard, and the theme the image template registry pins the request's images to.
#[derive(Clone, Debug, Default)]
pub struct CatalogApiCache {
    pub customer_id: Option<u32>,
    pub pinned_theme: Option<String>,
}

impl CatalogApiCache {
    /// `CatalogApiCache::VERSION_KEY`.
    pub const VERSION_KEY: &str = "shop_api_catalog_version";

    /// `CatalogApiCache::VERSION_TTL`, in seconds.
    pub const VERSION_TTL: u64 = 31_536_000;

    /// `CatalogApiCache::TTL`, in seconds.
    pub const TTL: u64 = 3600;

    /// `app(CatalogApiCache::class)` for a request with this customer signed in and this theme
    /// pinned (`TemplateRegistry::pinnedTheme()`).
    pub fn new(customer: Option<&Customer>, pinned_theme: Option<&str>) -> Self {
        Self {
            customer_id: customer.map(|customer| customer.id),
            pinned_theme: pinned_theme.map(str::to_owned),
        }
    }

    /// Port of `CatalogApiCache::version`: the current catalog version, 1 before any flush.
    pub async fn version(&self) -> laravel::Result<i64> {
        Ok(cache::get::<i64>(Self::VERSION_KEY).await?.unwrap_or(1))
    }

    /// Port of `CatalogApiCache::flush`: bumps the catalog version atomically, so every flush
    /// counts.
    pub async fn flush(&self) -> laravel::Result<()> {
        cache::add(Self::VERSION_KEY, 1i64, Duration::from_secs(Self::VERSION_TTL)).await?;

        cache::increment(Self::VERSION_KEY, 1).await?;

        Ok(())
    }

    /// Port of `CatalogApiCache::shouldCache`: only a guest's responses whose images are not
    /// pinned to a theme are cached.
    pub fn should_cache(&self) -> bool {
        self.customer_id.is_none() && self.pinned_theme.is_none()
    }

    /// Port of `CatalogApiCache::remember`: the cached response for the segment and parameters
    /// under the current catalog version, channel, theme, locale and currency, or the callback's,
    /// cached whenever [`Self::should_cache`] allows.
    pub async fn remember<T, F, Fut>(&self, segment: &str, params: &Value, callback: F) -> laravel::Result<T>
    where
        T: Serialize + DeserializeOwned,
        F: FnOnce() -> Fut,
        Fut: Future<Output = laravel::Result<T>>,
    {
        if !self.should_cache() {
            return callback().await;
        }

        let key = self.key(segment, params).await?;

        cache::remember(&key, Duration::from_secs(Self::TTL), callback).await
    }

    /// Port of `CatalogApiCache::key`.
    async fn key(&self, segment: &str, params: &Value) -> laravel::Result<String> {
        let core = core::load().await?;
        let channel = core.current_channel();

        let digest: String = Md5::digest(php::json_encode(params).as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();

        Ok([
            String::from("shop_api"),
            self.version().await?.to_string(),
            segment.to_owned(),
            core.config_flag("catalog.products.storefront.unavailable_last")
                .to_string(),
            channel.map(|channel| channel.id.to_string()).unwrap_or_default(),
            channel.and_then(|channel| channel.theme.clone()).unwrap_or_default(),
            core.current_locale()
                .map(|locale| locale.code.clone())
                .unwrap_or_default(),
            core.current_currency_code(),
            digest,
        ]
        .join(":"))
    }
}
