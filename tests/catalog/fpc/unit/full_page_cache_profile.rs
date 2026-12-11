//! Port of `packages/Webkul/FPC/tests/Unit/FullPageCacheProfileTest.php`.
//!
//! A request bound to a route is a [`StorefrontRequest`] carrying the route's middleware, and the
//! customer guard's signed-in customer travels on the request. `SystemConfig::getConfigData`
//! throwing is a database refusing every query of the settings store. The `ReflectionMethod` check
//! that the profile declares `cacheLifetimeInSeconds` itself becomes a call through Spatie's
//! `CacheProfile` contract, the way the response cache calls it.

use app::fpc::cache_profile::{self, CacheProfile, FullPageCacheProfile, StorefrontRequest};
use app::fpc::response_cache;
use app::models::customer::Customer;
use app::support::core::config;
use laravel::db::{self, QueryInfo};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::set_config;

/// `saveFullPageCacheSetting($field, $value)`: a Full Page Cache setting saved for the current
/// channel and locale.
async fn save_full_page_cache_setting(field: &str, value: Value) -> laravel::Result<()> {
    set_config(&[(&format!("cache_management.full_page_cache.settings.{field}"), value)]).await
}

/// `Request::create($uri, $method)`: a request matched to no route yet.
fn request(method: &str) -> StorefrontRequest {
    StorefrontRequest {
        method: method.into(),
        url: laravel::url::to("/"),
        route_middleware: None,
        customer_id: None,
    }
}

/// `requestOnRoute($middleware)`: a GET request bound to a route carrying the middleware.
fn request_on_route(middleware: &[&str]) -> StorefrontRequest {
    StorefrontRequest {
        route_middleware: Some(middleware.iter().map(|name| (*name).to_owned()).collect()),
        ..request("GET")
    }
}

/// `cacheableRequest()`: a request on a route the page cache middleware is attached to.
fn cacheable_request() -> StorefrontRequest {
    request_on_route(&["web", "shop", "cache.response"])
}

/// `uncacheableRequest()`: a request on a route the page cache middleware is not attached to.
fn uncacheable_request() -> StorefrontRequest {
    request_on_route(&["web", "shop"])
}

/// `beforeEach`: the profile, a request, and the page cache's deployment switch on.
fn set_up() -> (FullPageCacheProfile, StorefrontRequest) {
    response_cache::set_enabled(true);

    (FullPageCacheProfile, request("GET"))
}

// Enablement

#[laravel::test]
async fn should_serve_pages_from_the_cache_once_the_deployment_switch_and_the_admin_setting_are_both_on(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    save_full_page_cache_setting("enabled", json!("1")).await?;

    assert!(profile.enabled(&request).await);

    Ok(())
}

#[laravel::test]
async fn should_stop_serving_pages_from_the_cache_when_the_admin_turns_the_setting_off(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    save_full_page_cache_setting("enabled", json!("0")).await?;

    assert!(!profile.enabled(&request).await);

    Ok(())
}

#[laravel::test]
async fn should_serve_pages_from_the_cache_when_the_setting_has_never_been_saved(_app: Application) {
    let (profile, request) = set_up();

    assert!(profile.enabled(&request).await);
}

#[laravel::test]
async fn should_never_run_the_page_cache_for_a_signed_in_customer_so_their_own_pages_are_neither_served_nor_stored(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    save_full_page_cache_setting("enabled", json!("1")).await?;

    let customer = Customer::factory().create().await?;
    let signed_in = |request: StorefrontRequest| StorefrontRequest {
        customer_id: Some(customer.id),
        ..request
    };

    assert!(!profile.enabled(&signed_in(request)).await);
    assert!(!cache_profile::will_cache(&signed_in(cacheable_request())).await);

    Ok(())
}

#[laravel::test]
async fn should_keep_the_deployment_switch_as_the_final_word_over_the_admin_setting(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    response_cache::set_enabled(false);

    save_full_page_cache_setting("enabled", json!("1")).await?;

    assert!(!profile.enabled(&request).await);

    Ok(())
}

#[laravel::test]
async fn should_let_the_request_through_when_the_settings_store_cannot_be_read(_app: Application) {
    let (profile, request) = set_up();

    db::manager().before_executing(|query: &QueryInfo| {
        if query.sql.contains("core_config") {
            return Err(laravel::Error::msg("the database is not usable yet"));
        }

        Ok(())
    });

    assert!(profile.enabled(&request).await);
}

// Cache Lifetime

#[laravel::test]
async fn should_cache_a_page_for_the_number_of_minutes_configured_in_the_admin_panel(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    save_full_page_cache_setting("lifetime", json!("15")).await?;

    assert_eq!(profile.cache_lifetime_in_seconds(&request).await, 15 * 60);

    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_application_lifetime_when_no_admin_lifetime_is_set(_app: Application) {
    let (profile, request) = set_up();

    let application_lifetime = config::get("responsecache.cache.lifetime_in_seconds")
        .and_then(Value::as_u64)
        .unwrap_or_default();

    assert_eq!(profile.cache_lifetime_in_seconds(&request).await, application_lifetime);
}

#[laravel::test]
async fn should_fall_back_to_the_application_lifetime_when_the_admin_lifetime_is_cleared(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    response_cache::set_lifetime_in_seconds(3600);

    save_full_page_cache_setting("lifetime", json!("")).await?;

    assert_eq!(profile.cache_lifetime_in_seconds(&request).await, 3600);

    Ok(())
}

#[laravel::test]
async fn should_override_the_lifetime_method_the_response_cache_actually_calls(
    _app: Application,
) -> laravel::Result<()> {
    let (profile, request) = set_up();

    save_full_page_cache_setting("lifetime", json!("15")).await?;

    assert_eq!(
        <FullPageCacheProfile as CacheProfile>::cache_lifetime_in_seconds(&profile, &request).await,
        15 * 60
    );

    Ok(())
}

// Cacheable Requests

#[laravel::test]
async fn should_keep_caching_successful_storefront_get_requests(_app: Application) {
    let (profile, request) = set_up();

    assert!(profile.should_cache_request(&request).await);
    assert!(!profile.should_cache_request(&self::request("POST")).await);
}

#[laravel::test]
async fn should_report_a_storefront_page_as_one_the_cache_will_serve_to_everyone(
    _app: Application,
) -> laravel::Result<()> {
    let _ = set_up();

    save_full_page_cache_setting("enabled", json!("1")).await?;

    assert!(cache_profile::will_cache(&cacheable_request()).await);

    Ok(())
}

#[laravel::test]
async fn should_report_a_page_as_uncached_once_the_setting_is_off_so_views_keep_the_visitor_s_own_state(
    _app: Application,
) -> laravel::Result<()> {
    let _ = set_up();

    save_full_page_cache_setting("enabled", json!("0")).await?;

    assert!(!cache_profile::will_cache(&cacheable_request()).await);

    Ok(())
}

#[laravel::test]
async fn should_report_a_route_without_the_page_cache_middleware_as_uncached(_app: Application) -> laravel::Result<()> {
    let _ = set_up();

    save_full_page_cache_setting("enabled", json!("1")).await?;

    assert!(!cache_profile::will_cache(&uncacheable_request()).await);

    Ok(())
}
