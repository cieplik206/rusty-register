//! `\Webkul\FPC\FullPageCache::willCache()` in templates.

/// The hidden context key the page cache middleware sets when the response to the request will
/// be cached.
pub const WILL_CACHE_KEY: &str = "fpc_will_cache";

/// Records that the page cache stores the response to the request, as `willCache()` answers it.
pub fn set_will_cache(will_cache: bool) {
    laravel::context::add_hidden(WILL_CACHE_KEY, will_cache);
}

/// `FullPageCache::willCache()`: false unless the request's route runs the `cache.response`
/// middleware, which records its answer for the request.
pub fn full_page_cache_will_cache() -> bool {
    laravel::context::get_hidden::<bool>(WILL_CACHE_KEY).unwrap_or(false)
}
