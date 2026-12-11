//! Port of `packages/Webkul/FPC/tests/Feature/ProductsPerPageConfigTest.php`.

use app::admin::configuration;
use app::product::toolbar;
use app::support::core;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::fpc::FpcBench;

/// `saveProductsPerPage($value)`: the storefront per-page configuration saved through the admin's
/// save path.
async fn save_products_per_page(value: &str) -> laravel::Result<()> {
    let channel = core::load().await?.requested_channel_code();

    configuration::save(json!({
        "locale": null,
        "channel": channel,
        "catalog": {
            "products": {
                "storefront": {
                    "products_per_page": value,
                },
            },
        },
    }))
    .await
}

// Per-Page Options

#[laravel::test]
async fn should_build_the_storefront_per_page_options_from_a_comma_separated_configuration_without_a_manual_cache_clear(
    _app: Application,
) -> laravel::Result<()> {
    toolbar::available_limits().await?;

    save_products_per_page("11,22,33,44").await?;

    assert_eq!(toolbar::available_limits().await?, vec![11, 22, 33, 44]);

    Ok(())
}

#[laravel::test]
async fn should_normalise_a_messy_comma_separated_per_page_configuration(_app: Application) -> laravel::Result<()> {
    save_products_per_page("10, 20 ,30,30,0,abc,40").await?;

    assert_eq!(toolbar::available_limits().await?, vec![10, 20, 30, 40]);

    Ok(())
}

#[laravel::test]
async fn should_not_reuse_a_stale_per_page_response_across_successive_configuration_changes(
    _app: Application,
) -> laravel::Result<()> {
    save_products_per_page("10,20,30").await?;

    assert_eq!(toolbar::available_limits().await?, vec![10, 20, 30]);

    save_products_per_page("15,25,35,45").await?;

    assert_eq!(toolbar::available_limits().await?, vec![15, 25, 35, 45]);

    Ok(())
}

// Page Invalidation

#[laravel::test]
async fn should_drop_cached_storefront_pages_when_the_per_page_configuration_is_saved(
    _app: Application,
) -> laravel::Result<()> {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let home = bench.cache_page("/", None, None).await?;

    bench.assert_page_cached(&home, "").await?;

    save_products_per_page("10,20,30,40").await?;

    bench
        .assert_page_not_cached(
            &home,
            "Saving the per-page configuration must drop cached storefront pages so the new options render.",
        )
        .await
}
