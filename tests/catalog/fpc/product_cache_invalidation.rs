//! Port of `packages/Webkul/FPC/tests/Feature/ProductCacheInvalidationTest.php`.

use app::fpc::listeners::product as listener;
use app::models::category::Category;
use app::models::product::Product;
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{translate_category, url_key};
use crate::support::fpc::FpcBench;
use crate::support::product::{create_simple_product, fresh};

/// `categorise($product, $slug, $locale)`: the product put in a new category carrying the slug.
async fn categorise(product: &Product, slug: &str, locale: &str) -> laravel::Result<Category> {
    let category = Category::factory().create().await?;

    translate_category(&category, slug, locale).await?;

    db::table("product_categories")
        .insert(values! { product_id: product.id, category_id: category.id })
        .await?;

    Ok(category)
}

/// `beforeEach`: the page cache isolated for the test.
fn bench() -> FpcBench {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();
    bench
}

// Created And Updated Products

#[laravel::test]
async fn should_drop_the_product_page_and_the_home_page_when_a_product_is_created(
    _app: Application,
) -> laravel::Result<()> {
    let bench = bench();
    let product = create_simple_product(json!({})).await?;

    let home = bench.cache_page("/", None, None).await?;

    let page = bench
        .cache_page(&format!("/{}", url_key(&product).await?), None, None)
        .await?;

    listener::after_create(&product).await?;

    bench.assert_page_not_cached(&page, "").await?;

    bench
        .assert_page_not_cached(&home, "A new product is drawn in the home page carousels.")
        .await
}

#[laravel::test]
async fn should_drop_the_listing_pages_a_product_appears_on_when_it_is_updated(
    _app: Application,
) -> laravel::Result<()> {
    let bench = bench();
    let product = create_simple_product(json!({})).await?;

    categorise(&product, "summer-sale", "en").await?;

    let listing = bench.cache_page("/summer-sale", None, None).await?;

    listener::after_update(&fresh(&product).await?).await?;

    bench
        .assert_page_not_cached(
            &listing,
            "The category listing kept the price and image the product had before.",
        )
        .await
}

// Deleted Products

#[laravel::test]
async fn should_drop_the_product_pages_before_the_product_is_deleted(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let product = create_simple_product(json!({})).await?;

    let home = bench.cache_page("/", None, None).await?;

    let page = bench
        .cache_page(&format!("/{}", url_key(&product).await?), None, None)
        .await?;

    listener::before_delete(product.id).await?;

    bench.assert_page_not_cached(&page, "").await?;

    bench.assert_page_not_cached(&home, "").await
}

#[laravel::test]
async fn should_do_nothing_when_the_product_being_deleted_is_already_gone(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let home = bench.cache_page("/", None, None).await?;

    listener::before_delete(0).await?;

    bench.assert_page_cached(&home, "").await
}

// Forgettable Urls

#[laravel::test]
async fn should_list_the_home_page_and_every_listing_the_product_is_on_as_forgettable(
    _app: Application,
) -> laravel::Result<()> {
    let _bench = bench();
    let product = create_simple_product(json!({})).await?;

    categorise(&product, "summer-sale", "en").await?;

    let urls = listener::forgettable_urls(&fresh(&product).await?).await?;

    assert!(urls.contains(&"/".to_owned()), "{urls:?}");
    assert!(urls.contains(&format!("/{}", url_key(&product).await?)), "{urls:?}");
    assert!(urls.contains(&"/summer-sale".to_owned()), "{urls:?}");

    Ok(())
}
