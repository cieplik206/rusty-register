//! Port of `packages/Webkul/FPC/tests/Feature/CategoryCacheInvalidationTest.php`.

use app::fpc::listeners::category as listener;
use app::models::category::Category;
use laravel::testing::prelude::*;

use super::translate_category;
use crate::support::fpc::FpcBench;

/// `categoryWithSlug($slug, $locale, $category)`: a category, the given one or a new one, with a
/// slug in the locale.
async fn category_with_slug(slug: &str, locale: &str, category: Option<Category>) -> laravel::Result<Category> {
    let category = match category {
        Some(category) => category,
        None => Category::factory().create().await?,
    };

    translate_category(&category, slug, locale).await?;

    Ok(category)
}

/// `beforeEach`: the page cache isolated for the test.
fn bench() -> FpcBench {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();
    bench
}

// Created And Updated Categories

#[laravel::test]
async fn should_drop_the_home_page_when_a_category_is_created(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let category = category_with_slug("summer-sale", "en", None).await?;

    let home = bench.cache_page("/", None, None).await?;

    listener::after_create(&category).await?;

    bench
        .assert_page_not_cached(
            &home,
            "A new category is listed on the home page, which kept its old copy.",
        )
        .await
}

#[laravel::test]
async fn should_drop_both_the_category_page_and_the_home_page_when_a_category_is_updated(
    _app: Application,
) -> laravel::Result<()> {
    let bench = bench();
    let category = category_with_slug("summer-sale", "en", None).await?;

    let home = bench.cache_page("/", None, None).await?;

    let page = bench.cache_page("/summer-sale", None, None).await?;

    listener::after_update(&category).await?;

    bench.assert_page_not_cached(&page, "").await?;

    bench
        .assert_page_not_cached(
            &home,
            "The home page carousel kept the name and image the category had before.",
        )
        .await
}

#[laravel::test]
async fn should_drop_a_category_page_cached_under_a_second_locale(_app: Application) -> laravel::Result<()> {
    let mut bench = bench();
    let second_scope = bench.add_second_scope().await?;

    let category = category_with_slug("summer-sale", "en", None).await?;

    let second_locale = bench.second_locale.clone().expect("the second scope has a locale");
    let category = category_with_slug("sommer-schluss", &second_locale.code, Some(category)).await?;

    let translated = bench.cache_page("/sommer-schluss", Some(&second_scope), None).await?;

    listener::after_update(&category).await?;

    bench
        .assert_page_not_cached(&translated, "Only the scope the admin was browsing was forgotten.")
        .await
}

// Deleted Categories

#[laravel::test]
async fn should_drop_the_category_pages_before_the_category_is_deleted(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let category = category_with_slug("summer-sale", "en", None).await?;

    let home = bench.cache_page("/", None, None).await?;

    let page = bench.cache_page("/summer-sale", None, None).await?;

    listener::before_delete(category.id).await?;

    bench.assert_page_not_cached(&page, "").await?;

    bench.assert_page_not_cached(&home, "").await
}

#[laravel::test]
async fn should_do_nothing_when_the_category_being_deleted_is_already_gone(_app: Application) -> laravel::Result<()> {
    let bench = bench();
    let home = bench.cache_page("/", None, None).await?;

    listener::before_delete(0).await?;

    bench.assert_page_cached(&home, "").await
}
