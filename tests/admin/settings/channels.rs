//! Port of `packages/Webkul/Admin/tests/Feature/Settings/ChannelsTest.php`.

use app::models::core::{Channel, ChannelTranslation, Locale};
use app::support::core;
use app::support::faker::numerify;
use app::support::routes::Param;
use app::support::translator::{self, trans};
use laravel::http::client::Attachment;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

use crate::support::{admin_session, assert_see_text, fake, form_fields, login_as_admin, route, route_with};

/// `assertOnlyJsonValidationErrors($keys)`: these fields have errors, and no other field has.
fn assert_only_json_validation_errors(response: &TestResponse, fields: &[&str]) {
    response.assert_invalid(fields);

    let json = response.json();
    let mut actual: Vec<&str> = json["errors"]
        .as_object()
        .map(|errors| errors.keys().map(String::as_str).collect())
        .unwrap_or_default();
    actual.sort_unstable();

    let mut expected = fields.to_vec();
    expected.sort_unstable();

    assert_eq!(actual, expected, "unexpected validation errors");
}

/// `UploadedFile::fake()->image($name)`: a 10x10 PNG under the given name.
fn fake_image(name: &str) -> Attachment {
    Attachment::fake_image("image.png", 10, 10).named(name)
}

/// The SEO fields of a locale's channel translation, as the edit form posts them.
fn seo_fields(name: String, seo_title: String, description: Option<String>) -> Value {
    let mut fields = json!({
        "name": name,
        "seo_title": seo_title,
        "seo_description": fake(|f| f.sentence()),
        "seo_keywords": fake(|f| f.words(3)),
    });
    if let Some(description) = description {
        fields["description"] = json!(description);
    }
    fields
}

// Index

#[laravel::test]
async fn should_return_the_channel_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.channels.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.channels.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.settings.channels.index.create-btn", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_channel_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.channels.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_channel_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.channels.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.channels.create.title", &[]));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_channel(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = fake(|f| numerify(f, "code######"));
    let hostname = format!("http://{}", fake(|f| f.ipv4()));

    // `postJson` with `UploadedFile`s sends the files alongside the JSON fields.
    app.post(route("admin.settings.channels.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo[0]", fake_image("logo.png"))
        .attach("favicon[0]", fake_image("favicon.png"))
        .form(form_fields(json!({
            "code": code,
            "theme": code,
            "hostname": hostname,
            "root_category_id": 1,
            "default_locale_id": 1,
            "base_currency_id": 1,
            "name": fake(|f| f.name()),
            "description": fake(|f| f.sentence()),
            "inventory_sources": [1],
            "locales": [1],
            "currencies": [1],
            "seo_title": fake(|f| f.sentence()),
            "seo_description": fake(|f| f.sentence()),
            "seo_keywords": fake(|f| f.words(3)),
            "is_maintenance_on": false,
        })))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    app.assert_database_has(
        "channels",
        json!({
            "code": code,
            "hostname": hostname,
            "root_category_id": 1,
            "default_locale_id": 1,
            "base_currency_id": 1,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_name_the_logo_and_favicon_by_their_labels_when_they_are_not_images_on_store(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.channels.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo[image_0]", fake_image("logo.php"))
        .attach("favicon[image_0]", fake_image("favicon.php"))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[
            ("logo.image_0", "The Logo field"),
            ("favicon.image_0", "The Favicon field"),
        ]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.channels.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"])
        .assert_invalid(&["inventory_sources"])
        .assert_invalid(&["root_category_id"])
        .assert_invalid(&["locales"])
        .assert_invalid(&["default_locale_id"])
        .assert_invalid(&["currencies"])
        .assert_invalid(&["base_currency_id"])
        .assert_invalid(&["seo_title"])
        .assert_invalid(&["seo_description"])
        .assert_invalid(&["seo_keywords"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_channel_edit_page(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.settings.channels.edit", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.channels.edit.title", &[]));
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_channel(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let admin = login_as_admin().await?;

    let hostname = format!("http://{}", fake(|f| f.ipv4()));

    let mut data = Map::new();
    data.insert("code".into(), json!(channel.code));
    data.insert(
        translator::locale(),
        seo_fields(fake(|f| f.name()), fake(|f| f.sentence()), Some(fake(|f| f.sentence()))),
    );
    data.insert("hostname".into(), json!(hostname));
    data.insert("root_category_id".into(), json!(1));
    data.insert("default_locale_id".into(), json!(1));
    data.insert("base_currency_id".into(), json!(1));
    data.insert("inventory_sources".into(), json!([1]));
    data.insert("locales".into(), json!([1]));
    data.insert("currencies".into(), json!([1]));
    data.insert("is_maintenance_on".into(), json!(false));

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(Value::Object(data))
        .await
        .assert_redirect_to(route("admin.settings.channels.index"));

    app.assert_database_has(
        "channels",
        json!({ "id": channel.id, "code": channel.code, "hostname": hostname }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_name_the_logo_and_favicon_by_their_labels_when_they_are_not_images_on_update(
    app: Application,
) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo[image_0]", fake_image("logo.php"))
        .attach("favicon[image_0]", fake_image("favicon.php"))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[
            ("logo.image_0", "The Logo field"),
            ("favicon.image_0", "The Favicon field"),
        ]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["en.name"])
        .assert_invalid(&["en.seo_title"])
        .assert_invalid(&["en.seo_description"])
        .assert_invalid(&["en.seo_keywords"])
        .assert_invalid(&["inventory_sources"])
        .assert_invalid(&["root_category_id"])
        .assert_invalid(&["locales"])
        .assert_invalid(&["default_locale_id"])
        .assert_invalid(&["currencies"])
        .assert_invalid(&["base_currency_id"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_channel_name_longer_than_its_column_holds_on_update(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    let locale = translator::locale();

    let admin = login_as_admin().await?;

    let mut data = Map::new();
    data.insert("code".into(), json!(channel.code));
    data.insert(
        locale.clone(),
        seo_fields("a".repeat(256), fake(|f| f.sentence()), None),
    );
    data.insert("root_category_id".into(), json!(1));
    data.insert("default_locale_id".into(), json!(1));
    data.insert("base_currency_id".into(), json!(1));
    data.insert("inventory_sources".into(), json!([1]));
    data.insert("locales".into(), json!([1]));
    data.insert("currencies".into(), json!([1]));

    let response = app
        .put(route_with("admin.settings.channels.update", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(Value::Object(data))
        .await;

    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &[&format!("{locale}.name")]);
    Ok(())
}

#[laravel::test]
async fn should_save_seo_for_a_non_default_locale_via_the_locale_switcher(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let target_locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    let future_seo_title = fake(|f| f.sentence());

    let mut data = Map::new();
    data.insert("code".into(), json!(channel.code));
    data.insert(
        target_locale.code.clone(),
        seo_fields(fake(|f| f.name()), future_seo_title.clone(), None),
    );
    data.insert("hostname".into(), json!(format!("http://{}", fake(|f| f.ipv4()))));
    data.insert("root_category_id".into(), json!(1));
    data.insert("default_locale_id".into(), json!(1));
    data.insert("base_currency_id".into(), json!(1));
    data.insert("inventory_sources".into(), json!([1]));
    data.insert("locales".into(), json!([1]));
    data.insert("currencies".into(), json!([1]));

    app.put(route_with(
        "admin.settings.channels.update",
        vec![
            Param::Named("id".into(), channel.id.to_string()),
            Param::Named("locale".into(), target_locale.code.clone()),
        ],
    ))
    .with_session(admin_session(&admin))
    .json(Value::Object(data))
    .await
    .assert_redirect_to(route("admin.settings.channels.index"));

    // `$channel->fresh()->translate($targetLocale->code)`.
    let translation = ChannelTranslation::query()
        .filter(ChannelTranslation::channel_id.eq(channel.id))
        .filter(ChannelTranslation::locale.eq(&target_locale.code))
        .first()
        .await?;

    let translation = translation.expect("the channel is translated into the target locale");
    assert_eq!(
        translation
            .home_seo
            .as_ref()
            .and_then(|seo| seo.get("meta_title"))
            .and_then(Value::as_str),
        Some(future_seo_title.as_str())
    );
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_channel(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.settings.channels.delete", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.channels.index.delete-success", &[]),
    );

    app.assert_database_missing("channels", json!({ "id": channel.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_the_default_channel(app: Application) -> laravel::Result<()> {
    let core = core::load().await?;
    let channel = core.default_channel().expect("the installer seeds a channel");

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.channels.delete", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.settings.channels.index.last-delete-error", &[]),
        );

    app.assert_database_has("channels", json!({ "id": channel.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_channel_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.channels.delete", vec![999999.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}
