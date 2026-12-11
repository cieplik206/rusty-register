//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/SearchAndSeo/SitemapTest.php`.

use app::models::core::{Channel, ChannelTranslation};
use app::models::sitemap::Sitemap;
use app::sitemap::jobs::process_sitemap;
use app::support::core;
use app::support::routes::Param;
use app::support::translator::trans;
use laravel::model::{create, update};
use laravel::storage;
use laravel::str::random;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with, set_config};

/// `core()->getDefaultChannel()`.
async fn default_channel() -> laravel::Result<Channel> {
    Ok(core::load()
        .await?
        .default_channel()
        .expect("the installer seeds a channel")
        .clone())
}

/// `strtolower(fake()->word()).'.xml'`.
fn xml_file_name() -> String {
    format!("{}.xml", fake(|f| f.word()).to_lowercase())
}

// Index

#[laravel::test]
async fn should_return_the_sitemap_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.search_seo.sitemaps.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.sitemaps.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.sitemaps.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_list_the_sitemap_channels_by_their_names_in_the_current_locale(
    app: Application,
) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    // `fake()->unique()->lexify('??????')`.
    let name = format!("Zeta {}", random(6));

    update!(channel.translations() { name: name.clone() }).await?;

    create!(ChannelTranslation::factory() {
        channel_id: channel.id,
        locale: "fr",
        name: format!("Canal {}", random(6)),
    })
    .await?;

    let sitemap = Sitemap::factory().create().await?;

    let core = core::load().await?;
    let default_channel = core.default_channel().expect("the installer seeds a channel");

    sitemap.channels().sync([default_channel.id, channel.id]).await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.marketing.search_seo.sitemaps.index",
        vec![Param::Named("filters[id][0]".into(), sitemap.id.to_string())],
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
async fn should_deny_guest_access_to_the_sitemap_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.search_seo.sitemaps.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_sitemap(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let file_name = xml_file_name();

    let response = app
        .post(route("admin.marketing.search_seo.sitemaps.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "file_name": file_name,
            "path": "/",
            "channels": [default_channel().await?.id],
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.sitemaps.index.create.success", &[]),
    );

    app.assert_database_has("sitemaps", json!({ "file_name": file_name, "path": "/" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.search_seo.sitemaps.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["file_name"])
        .assert_invalid(&["path"])
        .assert_invalid(&["channels"]);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_sitemap(app: Application) -> laravel::Result<()> {
    let sitemap = Sitemap::factory().create().await?;

    let admin = login_as_admin().await?;

    let file_name = xml_file_name();

    let response = app
        .put(route("admin.marketing.search_seo.sitemaps.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": sitemap.id,
            "file_name": file_name,
            "path": sitemap.path,
            "channels": [default_channel().await?.id],
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.search-seo.sitemaps.index.edit.success", &[]),
    );

    app.assert_database_has("sitemaps", json!({ "id": sitemap.id, "file_name": file_name }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let sitemap = Sitemap::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.search_seo.sitemaps.update",
        vec![sitemap.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["file_name"])
    .assert_invalid(&["path"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_sitemap(app: Application) -> laravel::Result<()> {
    let sitemap = Sitemap::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.search_seo.sitemaps.delete",
            vec![sitemap.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.search-seo.sitemaps.index.edit.delete-success",
            &[],
        ),
    );

    app.assert_database_missing("sitemaps", json!({ "id": sitemap.id }))
        .await;
    Ok(())
}

// Generated Files

/// Laravel for Rust storage has no per-file visibility (`getVisibility($path) === 'public'`):
/// a file is readable by anyone when its disk serves it without a signature. The closest port
/// fetches each generated file from its public URL, unsigned, as a visitor would.
#[laravel::test]
async fn should_write_a_generated_sitemap_the_web_server_can_read(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    set_config(&[("general.sitemap.settings.enabled", json!(1))]).await?;

    let mut sitemap = Sitemap::factory().create().await?;

    sitemap.channels().sync([default_channel().await?.id]).await?;

    sitemap.load(Sitemap::channels).await?;

    process_sitemap(&sitemap).await?;

    let generated: Vec<String> = disk.all_files("").try_collect().await?;

    assert!(!generated.is_empty(), "no sitemap file was generated");

    for path in &generated {
        app.get(disk.url(path).await?).await.assert_ok();
    }
    Ok(())
}
