//! Port of `packages/Webkul/Admin/tests/Feature/CMS/PageTest.php`.

use app::models::cms::{Page, PageTranslation, PageTranslationFactory};
use app::models::core::{Channel, ChannelTranslation};
use app::support::core;
use app::support::routes::Param;
use app::support::translator::{self, trans};
use laravel::model::{create, update};
use laravel::str::random;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

use crate::support::{admin_session, assert_see_text, login_as_admin, route, route_with};

/// `createCmsPage()`: a CMS page with its translation and channel assignment.
async fn create_cms_page(
    overrides: impl FnOnce(PageTranslationFactory) -> PageTranslationFactory,
) -> laravel::Result<Page> {
    let page = Page::factory().create().await?;

    let page_id = page.id;
    overrides(PageTranslation::factory().state(move |translation, _| translation.cms_page_id(page_id)))
        .create()
        .await?;

    page.channels().sync([1u32]).await?;

    Page::find_or_fail(page.id).await
}

/// `createCmsPage()` without overrides.
async fn create_default_cms_page() -> laravel::Result<Page> {
    create_cms_page(|translation| translation).await
}

/// `fake()->sentence()`.
fn sentence() -> String {
    format!("Lorem {} ipsum dolor sit.", random(8).to_lowercase())
}

/// `fake()->unique()->slug()`.
fn unique_slug() -> String {
    format!("{}-{}-{}", random(6), random(6), random(6)).to_lowercase()
}

/// `fake()->unique()->lexify('??????')`.
fn unique_lexify() -> String {
    random(6)
}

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

// Index

#[laravel::test]
async fn should_return_the_cms_pages_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.cms.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.cms.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_list_the_cms_page_channels_by_their_names_in_the_current_locale(
    app: Application,
) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let name = format!("Zeta {}", unique_lexify());

    update!(channel.translations() { name: name.clone() }).await?;

    create!(ChannelTranslation::factory() {
        channel_id: channel.id,
        locale: "fr",
        name: format!("Canal {}", unique_lexify()),
    })
    .await?;

    let page = create_cms_page(|translation| translation.state(|translation, _| translation.locale("en"))).await?;

    let core = core::load().await?;
    let default_channel = core.default_channel().expect("the installer seeds a channel");

    page.channels().sync([default_channel.id, channel.id]).await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.cms.index",
        vec![Param::Named("filters[id][0]".into(), page.id.to_string())],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .header("x-requested-with", "XMLHttpRequest")
    .await
    .assert_ok()
    .assert_json_count_at("records", 1)
    .assert_json_path(
        "records.0.channel",
        format!("{}, {}", core.channel_name(default_channel), name),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_cms_pages_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.cms.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_cms_page_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.cms.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.cms.create.title", &[]));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_cms_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = sentence();
    let url_key = unique_slug();

    app.post(route("admin.cms.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "page_title": title,
            "url_key": url_key,
            "html_content": "<p>Test content</p>",
            "channels": [1],
            "meta_title": sentence(),
            "meta_keywords": format!("{} {} {}", random(5), random(5), random(5)).to_lowercase(),
            "meta_description": sentence(),
        }))
        .await
        .assert_redirect_to(route("admin.cms.index"));

    app.assert_database_has(
        "cms_page_translations",
        json!({ "page_title": title, "url_key": url_key }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.cms.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["url_key"])
        .assert_invalid(&["page_title"])
        .assert_invalid(&["html_content"])
        .assert_invalid(&["channels"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_url_key_already_exists_on_store(app: Application) -> laravel::Result<()> {
    create_cms_page(|translation| translation.state(|translation, _| translation.url_key("existing-slug"))).await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.cms.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "page_title": sentence(),
            "url_key": "existing-slug",
            "html_content": "<p>Content</p>",
            "channels": [1],
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["url_key"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_cms_page_edit_page(app: Application) -> laravel::Result<()> {
    let page = create_default_cms_page().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.cms.edit", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.cms.edit.title", &[]));
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_cms_page(app: Application) -> laravel::Result<()> {
    let locale = translator::locale();

    let admin = login_as_admin().await?;

    let original_slug = unique_slug();

    app.post(route("admin.cms.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "page_title": "Original Title",
            "url_key": original_slug,
            "html_content": "<p>Original content</p>",
            "channels": [1],
        }))
        .await
        .assert_redirect_to(route("admin.cms.index"));

    let page = PageTranslation::query()
        .filter(PageTranslation::url_key.eq(&original_slug))
        .first_or_fail()
        .await?;
    let page_id = page.cms_page_id;

    let title = sentence();

    let mut payload = Map::new();
    payload.insert(
        locale.clone(),
        json!({
            "page_title": title,
            "url_key": original_slug,
            "html_content": "<p>Updated content</p>",
        }),
    );
    payload.insert("channels".into(), json!([1]));
    payload.insert("locale".into(), json!(locale));

    app.put(route_with(
        "admin.cms.update",
        vec![
            Param::Named("id".into(), page_id.to_string()),
            Param::Named("locale".into(), locale.clone()),
        ],
    ))
    .with_session(admin_session(&admin))
    .json(Value::Object(payload))
    .await
    .assert_redirect_to(route("admin.cms.index"));

    app.assert_database_has(
        "cms_page_translations",
        json!({
            "cms_page_id": page_id,
            "page_title": title,
            "url_key": original_slug,
            "locale": locale,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let page = create_default_cms_page().await?;
    let locale = translator::locale();

    let admin = login_as_admin().await?;

    let mut payload = Map::new();
    payload.insert(locale.clone(), json!([]));

    app.put(route_with("admin.cms.update", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .json(Value::Object(payload))
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("{locale}.url_key")])
        .assert_invalid(&[&format!("{locale}.page_title")])
        .assert_invalid(&[&format!("{locale}.html_content")])
        .assert_invalid(&["channels"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_page_title_or_url_key_longer_than_their_columns_hold_on_update(
    app: Application,
) -> laravel::Result<()> {
    let page = create_default_cms_page().await?;
    let locale = translator::locale();

    let admin = login_as_admin().await?;

    let mut payload = Map::new();
    payload.insert(
        locale.clone(),
        json!({
            "page_title": "a".repeat(256),
            "url_key": "b".repeat(256),
            "html_content": "<p>Content</p>",
        }),
    );
    payload.insert("channels".into(), json!([1]));
    payload.insert("locale".into(), json!(locale));

    let response = app
        .put(route_with("admin.cms.update", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .json(Value::Object(payload))
        .await;

    response.assert_unprocessable();
    assert_only_json_validation_errors(
        &response,
        &[&format!("{locale}.page_title"), &format!("{locale}.url_key")],
    );
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_cms_page(app: Application) -> laravel::Result<()> {
    let page = create_default_cms_page().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.cms.delete", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.cms.delete-success", &[]));

    app.assert_database_missing("cms_pages", json!({ "id": page.id })).await;
    app.assert_database_missing("cms_page_translations", json!({ "cms_page_id": page.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_cms_pages(app: Application) -> laravel::Result<()> {
    let pages = vec![create_default_cms_page().await?, create_default_cms_page().await?];

    let admin = login_as_admin().await?;

    let indices: Vec<u32> = pages.iter().map(|page| page.id).collect();

    app.post(route("admin.cms.mass_delete"))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": indices }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.cms.index.datagrid.mass-delete-success", &[]),
        );

    for page in &pages {
        app.assert_database_missing("cms_pages", json!({ "id": page.id })).await;
    }
    Ok(())
}
