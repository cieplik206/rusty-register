//! Port of `Core/tests/Unit/ChannelTest.php`.

use app::models::core::{Channel, Locale};
use laravel::model::update;
use laravel::testing::prelude::*;

/// `beforeEach`: a channel holding a single locale, which is also its default.
async fn channel_with_locale() -> laravel::Result<(Channel, Locale)> {
    let channel_locale = Locale::factory().create().await?;

    let mut channel = Channel::factory().create().await?;

    channel.locales().sync([channel_locale.id]).await?;

    update!(channel {
        default_locale_id: channel_locale.id
    })
    .await?;

    Ok((channel, channel_locale))
}

// ============================================================================
// Locale Resolution
// ============================================================================

#[laravel::test]
async fn should_keep_a_locale_code_the_channel_has(_app: Application) -> laravel::Result<()> {
    let (channel, channel_locale) = channel_with_locale().await?;

    assert_eq!(
        channel.resolve_locale_code(Some(&channel_locale.code)).await?,
        channel_locale.code
    );
    Ok(())
}

#[laravel::test]
async fn should_resolve_a_locale_code_the_channel_lacks_to_the_channel_default_locale(
    _app: Application,
) -> laravel::Result<()> {
    let (channel, channel_locale) = channel_with_locale().await?;

    let other_locale = Locale::factory().create().await?;

    assert_eq!(
        channel.resolve_locale_code(Some(&other_locale.code)).await?,
        channel_locale.code
    );
    Ok(())
}

#[laravel::test]
async fn should_resolve_a_missing_locale_code_to_the_channel_default_locale(_app: Application) -> laravel::Result<()> {
    let (channel, channel_locale) = channel_with_locale().await?;

    assert_eq!(channel.resolve_locale_code(None).await?, channel_locale.code);
    Ok(())
}
