//! Port of `packages/Webkul/Shop/tests/Feature/StorefrontFallbackTest.php`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use app::models::category::{Category, CategoryTranslation};
use app::support::core::config;
use app::support::views;
use laravel::testing::prelude::*;

// Paths Under The Admin Url

async fn should_answer_a_path_under_the_admin_url_that_no_admin_route_matches_as_not_found_showing_no_storefront_page(
    app: Application,
    path: &str,
) -> laravel::Result<()> {
    let shown = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&shown);

    views::composer(
        &["shop::home.index", "shop::categories.view", "shop::products.view"],
        move || seen.store(true, Ordering::SeqCst),
    );

    app.get(format!("/{}/{path}", config::admin_url().trim_matches('/')))
        .await
        .assert_not_found();

    assert!(!shown.load(Ordering::SeqCst));
    Ok(())
}

/// The `path naming a storefront category` row: the slug of a new category.
async fn storefront_category_slug() -> laravel::Result<String> {
    let category = Category::factory().has_translations().create().await?;

    Ok(CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category.id))
        .first_or_fail()
        .await?
        .slug)
}

#[laravel::test]
async fn should_answer_a_path_under_the_admin_url_that_no_admin_route_matches_as_not_found_showing_no_storefront_page_73c50b4a(
    app: Application,
) -> laravel::Result<()> {
    let slug = storefront_category_slug().await?;

    should_answer_a_path_under_the_admin_url_that_no_admin_route_matches_as_not_found_showing_no_storefront_page(
        app, &slug,
    )
    .await
}

#[laravel::test]
async fn should_answer_a_path_under_the_admin_url_that_no_admin_route_matches_as_not_found_showing_no_storefront_page_b7e850c7(
    app: Application,
) -> laravel::Result<()> {
    should_answer_a_path_under_the_admin_url_that_no_admin_route_matches_as_not_found_showing_no_storefront_page(
        app,
        "report.html",
    )
    .await
}
