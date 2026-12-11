//! Port of `Core/tests/Unit/RepositoryCacheInvalidationTest.php`.
//!
//! `Event::listen(RepositoryEntityCreated::class, ...)` registers the listener on the test's
//! application (`with_events`), which reads the repository back the moment the event fires. The
//! uploads PHP puts on the request (`logo`, `logo_path`) are passed to the repository as
//! `Upload`s.

use std::hash::{BuildHasher, RandomState};
use std::path::Path;

use app::models::core::{Channel, Currency, Locale};
use app::support::core;
use app::support::core::repositories::channels::{self, ChannelImages};
use app::support::core::repositories::{RepositoryEntityCreated, RepositoryEntityUpdated, Upload, currencies, locales};
use laravel::event::Event;
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

/// `random_int($min, $max)`.
fn random_int(min: u64, max: u64) -> u64 {
    min + RandomState::new().hash_one(min) % (max - min + 1)
}

/// `UploadedFile::fake()->image($name)`.
async fn fake_image(name: &str) -> laravel::Result<Upload> {
    let contents = Attachment::fake_image(name, 10, 10).read(Path::new("")).await?;

    Ok(Upload {
        client_name: name.to_owned(),
        contents: contents.to_vec(),
    })
}

/// `Storage::fake()` on the default disk.
fn fake_default_disk() -> laravel::Result<()> {
    storage::fake(&laravel::config().filesystems.default)?;
    Ok(())
}

/// `Event::listen(RepositoryEntityCreated::class, fn () => $channelRepository->all())`.
fn app_reading_channels_on_create() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen(async |_: Event<RepositoryEntityCreated>| {
                let _ = channels::all().await;
            });
        })
        .create()
}

/// `Event::listen(RepositoryEntityUpdated::class, fn () => $channelRepository->all())`.
fn app_reading_channels_on_update() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen(async |_: Event<RepositoryEntityUpdated>| {
                let _ = channels::all().await;
            });
        })
        .create()
}

/// `Event::listen(RepositoryEntityCreated::class, fn () => $localeRepository->all())`.
fn app_reading_locales_on_create() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen(async |_: Event<RepositoryEntityCreated>| {
                let _ = locales::all().await;
            });
        })
        .create()
}

/// `Event::listen(RepositoryEntityUpdated::class, fn () => $localeRepository->all())`.
fn app_reading_locales_on_update() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen(async |_: Event<RepositoryEntityUpdated>| {
                let _ = locales::all().await;
            });
        })
        .create()
}

/// The ids of the inventory sources a channel holds.
async fn inventory_source_ids(channel: &Channel) -> laravel::Result<Vec<u32>> {
    Ok(channel
        .inventory_sources()
        .get()
        .await?
        .into_iter()
        .map(|source| source.id)
        .collect())
}

// ============================================================================
// Channel Cache
// ============================================================================

#[laravel::test(app = app_reading_channels_on_create)]
async fn should_invalidate_the_channel_cache_once_create_has_written_its_image() -> laravel::Result<()> {
    fake_default_disk()?;

    let existing = channels::find(1).await?.expect("the default channel exists");

    let images = ChannelImages {
        logo: vec![fake_image("channel-logo.png").await?],
        favicon: Vec::new(),
    };

    let channel = channels::create(
        json!({
            "code": format!("probe{}", random_int(1000, 9999)),
            "name": "Probe channel",
            "hostname": format!("probe-{}.test", random_int(1000, 9999)),
            "root_category_id": existing.root_category_id,
            "default_locale_id": existing.default_locale_id,
            "base_currency_id": existing.base_currency_id,
            "locales": [existing.default_locale_id],
            "currencies": [existing.base_currency_id],
            "inventory_sources": inventory_source_ids(&existing).await?,
        }),
        images,
    )
    .await?;

    let cached = channels::all()
        .await?
        .into_iter()
        .find(|cached| cached.id == channel.id);

    assert!(cached.expect("the channel is listed").logo.is_some());
    Ok(())
}

#[laravel::test(app = app_reading_channels_on_update)]
async fn should_invalidate_the_channel_cache_once_update_has_removed_its_image() -> laravel::Result<()> {
    let mut channel = channels::find(1).await?.expect("the default channel exists");

    update!(channel {
        logo: "channels/1/before.png"
    })
    .await?;

    let name = core::load().await?.channel_name(&channel);

    channels::update(
        json!({
            "code": channel.code,
            "name": name,
            "hostname": channel.hostname,
            "root_category_id": channel.root_category_id,
            "default_locale_id": channel.default_locale_id,
            "base_currency_id": channel.base_currency_id,
            "locales": [channel.default_locale_id],
            "currencies": [channel.base_currency_id],
            "inventory_sources": inventory_source_ids(&channel).await?,
        }),
        1,
        ChannelImages {
            logo: Vec::new(),
            favicon: Vec::new(),
        },
    )
    .await?;

    let cached = channels::all().await?.into_iter().find(|cached| cached.id == 1);

    assert!(cached.expect("the channel is listed").logo.is_none());
    Ok(())
}

// ============================================================================
// Currency Cache
// ============================================================================

#[laravel::test]
async fn should_invalidate_the_currency_cache_when_a_currency_is_deleted(_app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    currencies::all().await?;

    currencies::delete(currency.id).await?;

    assert!(currencies::all().await?.iter().all(|cached| cached.id != currency.id));
    Ok(())
}

// ============================================================================
// Locale Cache
// ============================================================================

#[laravel::test(app = app_reading_locales_on_create)]
async fn should_invalidate_the_locale_cache_once_create_has_written_its_image() -> laravel::Result<()> {
    fake_default_disk()?;

    let locale = locales::create(
        json!({
            "code": format!("xx{}", random_int(1000, 9999)),
            "name": "Probe locale",
            "direction": "ltr",
        }),
        vec![fake_image("locale-logo.png").await?],
    )
    .await?;

    let cached = locales::all().await?.into_iter().find(|cached| cached.id == locale.id);

    assert!(cached.expect("the locale is listed").logo_path.is_some());
    Ok(())
}

#[laravel::test(app = app_reading_locales_on_update)]
async fn should_invalidate_the_locale_cache_once_update_has_removed_its_image() -> laravel::Result<()> {
    let locale = laravel::model::create!(Locale::factory() { logo_path: "locales/before.png" }).await?;

    locales::update(
        json!({
            "code": locale.code,
            "name": locale.name,
            "direction": locale.direction,
        }),
        locale.id,
        Vec::new(),
    )
    .await?;

    let cached = locales::all().await?.into_iter().find(|cached| cached.id == locale.id);

    assert!(cached.expect("the locale is listed").logo_path.is_none());
    Ok(())
}

#[laravel::test]
async fn should_invalidate_the_locale_cache_when_a_locale_is_deleted(_app: Application) -> laravel::Result<()> {
    let locale = Locale::factory().create().await?;

    locales::all().await?;

    locales::delete(locale.id).await?;

    assert!(locales::all().await?.iter().all(|cached| cached.id != locale.id));
    Ok(())
}
