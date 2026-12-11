//! Port of `packages/Webkul/Admin/tests/Feature/Configuration/CopyrightContentChannelTest.php`.

use app::models::core::CoreConfig;
use app::support::core;
use laravel::model::create;
use laravel::testing::prelude::*;

/// `copyrightContentField()`: the setting holding the storefront footer copyright notice.
const COPYRIGHT_CONTENT_FIELD: &str = "general.content.footer.copyright_content";

/// `storeCopyrightContent($value, $channel, $locale)`: the notice for one channel and locale,
/// past the configuration cache (`CacheGeneration::bump`).
async fn store_copyright_content(value: &str, channel: &str, locale: &str) -> laravel::Result<()> {
    create!(CoreConfig {
        code: COPYRIGHT_CONTENT_FIELD.to_owned(),
        value: value.to_owned(),
        channel_code: Some(channel.to_owned()),
        locale_code: Some(locale.to_owned()),
    })
    .await?;

    core::refresh().await?;
    Ok(())
}

/// `core()->getConfigData($field, $channel, $locale)`.
async fn config_data(channel: &str, locale: &str) -> laravel::Result<serde_json::Value> {
    Ok(core::load()
        .await?
        .config_data_in(COPYRIGHT_CONTENT_FIELD, Some(channel), Some(locale)))
}

// Channel Scope

#[laravel::test]
async fn should_resolve_the_copyright_notice_per_channel(_app: Application) -> laravel::Result<()> {
    store_copyright_content("First channel notice", "first", "en").await?;
    store_copyright_content("Second channel notice", "second", "en").await?;

    assert_eq!(config_data("first", "en").await?, json!("First channel notice"));
    assert_eq!(config_data("second", "en").await?, json!("Second channel notice"));
    Ok(())
}

// Locale Scope

#[laravel::test]
async fn should_resolve_the_copyright_notice_per_locale_within_a_channel(_app: Application) -> laravel::Result<()> {
    store_copyright_content("English notice", "first", "en").await?;
    store_copyright_content("German notice", "first", "de").await?;

    assert_eq!(config_data("first", "en").await?, json!("English notice"));
    assert_eq!(config_data("first", "de").await?, json!("German notice"));
    Ok(())
}
