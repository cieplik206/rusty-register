//! Port of `packages/Webkul/Admin/tests/Feature/Settings/ChannelMediaSeoTest.php`.

use app::models::core::{Channel, ChannelTranslation};
use app::support::translator;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

use crate::support::{ScreenAssertions, admin_session, fake, form_fields, login_as_admin, merge, route, route_with};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `makeChannelWithLogo()`: a channel whose logo and favicon files exist on the storage disk.
async fn make_channel_with_logo() -> laravel::Result<Channel> {
    let mut channel = Channel::factory().create().await?;

    let logo = format!("channels/{}/mn73kdla.png", channel.id);
    let favicon = format!("channels/{}/qp02shwe.ico", channel.id);

    update!(channel {
        logo: Some(logo.clone()),
        favicon: Some(favicon.clone()),
    })
    .await?;

    storage::put(&logo, "logo-contents").await?;
    storage::put(&favicon, "favicon-contents").await?;

    Ok(channel)
}

/// `channelUpdatePayload($channel, $extra)`: the payload that updates a channel, with the given
/// fields overriding the defaults.
fn channel_update_payload(channel: &Channel, extra: Value) -> Value {
    // `substr(fake()->paragraph(), 0, 50)`.
    let paragraph = || -> String { fake(|f| f.paragraph()).chars().take(50).collect() };

    let mut payload = Map::new();
    payload.insert("code".into(), json!(channel.code));
    payload.insert(
        translator::locale(),
        json!({
            "name": fake(|f| f.name()),
            // `fake()->title()`: a courtesy title.
            "seo_title": fake(|f| f.pick(&["Mr.", "Mrs.", "Ms.", "Miss", "Dr.", "Prof."]).to_string()),
            "seo_description": paragraph(),
            "seo_keywords": fake(|f| f.name()),
            "description": paragraph(),
        }),
    );
    payload.insert("hostname".into(), json!(format!("http://{}", fake(|f| f.ipv4()))));
    payload.insert("root_category_id".into(), json!(1));
    payload.insert("default_locale_id".into(), json!(1));
    payload.insert("base_currency_id".into(), json!(1));
    payload.insert("inventory_sources".into(), json!([1]));
    payload.insert("locales".into(), json!([1]));
    payload.insert("currencies".into(), json!([1]));

    merge(Value::Object(payload), extra)
}

/// The channel's translation in the application locale, which `$channel->logo_alt` reads.
async fn current_translation(channel_id: u32) -> laravel::Result<Option<ChannelTranslation>> {
    ChannelTranslation::query()
        .filter(ChannelTranslation::channel_id.eq(channel_id))
        .filter(ChannelTranslation::locale.eq(translator::locale()))
        .first()
        .await
}

// Edit Page

#[laravel::test]
async fn should_render_the_seo_drawer_on_the_channel_edit_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let channel = make_channel_with_logo().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.settings.channels.edit", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows("logo_meta")
        .assert_screen_shows("favicon_meta");
    Ok(())
}

// Saving Image Meta

#[laravel::test]
async fn should_save_the_alt_text_of_the_channel_logo(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let channel = make_channel_with_logo().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(channel_update_payload(
            &channel,
            json!({
                "logo": { "logo": "" },
                "logo_meta": { "logo": { "alt_text": "Acme Store" } },
                "favicon": { "favicon": "" },
            }),
        ))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    let translation = current_translation(channel.id).await?;
    assert_eq!(
        translation.and_then(|translation| translation.logo_alt),
        Some("Acme Store".into())
    );
    Ok(())
}

#[laravel::test]
async fn should_rename_the_channel_logo_while_keeping_its_extension(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let channel = make_channel_with_logo().await?;

    let original_path = channel.logo.clone().expect("the channel has a logo");

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(channel_update_payload(
            &channel,
            json!({
                "logo": { "logo": "" },
                "logo_meta": { "logo": { "file_name": "Acme Store Logo" } },
                "favicon": { "favicon": "" },
            }),
        ))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    let expected = format!("channels/{}/acme-store-logo.png", channel.id);

    assert_eq!(Channel::find_or_fail(channel.id).await?.logo, Some(expected.clone()));

    disk.assert_exists(&expected).await;

    disk.assert_missing(&original_path).await;
    Ok(())
}

#[laravel::test]
async fn should_rename_the_channel_favicon_while_keeping_its_ico_extension(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let channel = make_channel_with_logo().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(channel_update_payload(
            &channel,
            json!({
                "logo": { "logo": "" },
                "favicon": { "favicon": "" },
                "favicon_meta": { "favicon": { "file_name": "Acme Favicon" } },
            }),
        ))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    assert_eq!(
        Channel::find_or_fail(channel.id).await?.favicon,
        Some(format!("channels/{}/acme-favicon.ico", channel.id))
    );
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_name_a_newly_uploaded_channel_logo_after_the_requested_file_name(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let channel = Channel::factory().create().await?;

    let admin = login_as_admin().await?;

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo[image_0]", Attachment::fake_image("DSC_0003.png", 20, 20))
        .form(form_fields(channel_update_payload(
            &channel,
            json!({
                "logo_meta": { "image_0": { "alt_text": "Acme Store", "file_name": "Acme Store Logo" } },
            }),
        )))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    let fresh = Channel::find_or_fail(channel.id).await?;

    assert_eq!(fresh.logo, Some(format!("channels/{}/acme-store-logo.png", fresh.id)));

    let translation = current_translation(fresh.id).await?;
    assert_eq!(
        translation.and_then(|translation| translation.logo_alt),
        Some("Acme Store".into())
    );

    disk.assert_exists(fresh.logo.as_deref().unwrap_or_default()).await;
    Ok(())
}

// Validation And Removal

#[laravel::test]
async fn should_reject_a_channel_alt_text_longer_than_the_column_allows(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let channel = make_channel_with_logo().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(channel_update_payload(
            &channel,
            json!({
                "logo": { "logo": "" },
                "logo_meta": { "logo": { "alt_text": "a".repeat(256) } },
            }),
        ))
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_drop_the_channel_logo_alt_text_when_the_logo_is_removed(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let channel = make_channel_with_logo().await?;

    // `$channel->translateOrNew(app()->getLocale())->logo_alt = 'Acme Store'; $channel->save();`
    match current_translation(channel.id).await? {
        Some(mut translation) => {
            update!(translation {
                logo_alt: Some("Acme Store".to_owned())
            })
            .await?;
        }
        None => {
            create!(ChannelTranslation::factory() {
                channel_id: channel.id,
                locale: translator::locale(),
                logo_alt: Some("Acme Store".to_owned()),
            })
            .await?;
        }
    }

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(channel_update_payload(
            &channel,
            json!({ "favicon": { "favicon": "" } }),
        ))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    let fresh = Channel::find_or_fail(channel.id).await?;

    assert_eq!(fresh.logo, None);

    let translation = current_translation(fresh.id).await?;
    assert_eq!(translation.and_then(|translation| translation.logo_alt), None);
    Ok(())
}
