//! Port of `packages/Webkul/Shop/tests/Feature/HeaderCategoriesTest.php`.

// Dataset rows are named `case__dataset_row`, as the coverage map reads them.
#![allow(non_snake_case)]

use app::models::core::{Channel, Locale};
use app::support::core;
use laravel::testing::prelude::*;

/// `core()->getCurrentChannel()`.
async fn current_channel() -> laravel::Result<Channel> {
    core::load()
        .await?
        .current_channel()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}

/// `core()->getCurrentChannel()->default_locale->code`.
async fn default_locale_code() -> laravel::Result<String> {
    let core = core::load().await?;
    let channel = core
        .current_channel()
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    core.channel_default_locale(channel)
        .map(|locale| locale.code.clone())
        .ok_or_else(|| laravel::Error::msg("The current channel has no default locale."))
}

/// `categoriesStorageKey($localeCode)`: the key the storefront keeps the category tree of a locale
/// under in the browser.
async fn categories_storage_key(locale_code: &str) -> laravel::Result<String> {
    let channel_code = core::load()
        .await?
        .current_channel_code()
        .unwrap_or_default()
        .to_owned();

    Ok(format!("categories:{channel_code}:{locale_code}"))
}

/// `localeOfferedByTheChannel()`: a locale added to the current channel, as the admin does when a
/// store offers another language.
async fn locale_offered_by_the_channel() -> laravel::Result<Locale> {
    let locale = Locale::factory().create().await?;

    current_channel().await?.locales().attach(&locale).await?;

    core::refresh().await?;

    Ok(locale)
}

// Category Tree Cache

async fn should_keep_the_header_category_tree_in_the_browser_under_the_key_of_the_channel_and_the_locale(
    app: Application,
    path: &str,
    uses: usize,
) -> laravel::Result<()> {
    let response = app.get(path).await;
    response.assert_ok();
    let content = response.text();

    let key = categories_storage_key(&default_locale_code().await?).await?;

    assert_eq!(content.matches(&key).count(), uses);
    Ok(())
}

#[laravel::test]
async fn should_keep_the_header_category_tree_in_the_browser_under_the_key_of_the_channel_and_the_locale__dataset_home_9c6485ad(
    app: Application,
) -> laravel::Result<()> {
    should_keep_the_header_category_tree_in_the_browser_under_the_key_of_the_channel_and_the_locale(app, "/", 3).await
}

#[laravel::test]
async fn should_keep_the_header_category_tree_in_the_browser_under_the_key_of_the_channel_and_the_locale__dataset_any_o_c8934d1d(
    app: Application,
) -> laravel::Result<()> {
    should_keep_the_header_category_tree_in_the_browser_under_the_key_of_the_channel_and_the_locale(
        app,
        "/contact-us",
        2,
    )
    .await
}

async fn should_switch_the_header_category_tree_with_the_locale_on_any_page_not_only_on_the_home_page(
    app: Application,
    path: &str,
    uses: usize,
) -> laravel::Result<()> {
    let default_locale_code = default_locale_code().await?;

    let locale = locale_offered_by_the_channel().await?;

    let response = app.get(format!("{path}?locale={}", locale.code)).await;
    response.assert_ok();
    let content = response.text();

    assert_eq!(
        content.matches(&categories_storage_key(&locale.code).await?).count(),
        uses
    );
    assert_eq!(
        content
            .matches(&categories_storage_key(&default_locale_code).await?)
            .count(),
        0
    );
    Ok(())
}

#[laravel::test]
async fn should_switch_the_header_category_tree_with_the_locale_on_any_page_not_only_on_the_home_page__dataset_home_pag_7019afde(
    app: Application,
) -> laravel::Result<()> {
    should_switch_the_header_category_tree_with_the_locale_on_any_page_not_only_on_the_home_page(app, "/", 3).await
}

#[laravel::test]
async fn should_switch_the_header_category_tree_with_the_locale_on_any_page_not_only_on_the_home_page__dataset_any_othe_bf2ed6fe(
    app: Application,
) -> laravel::Result<()> {
    should_switch_the_header_category_tree_with_the_locale_on_any_page_not_only_on_the_home_page(app, "/contact-us", 2)
        .await
}
