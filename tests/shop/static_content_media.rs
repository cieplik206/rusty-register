//! Port of `packages/Webkul/Shop/tests/Feature/StaticContentMediaTest.php`.

// Dataset rows are named `case__dataset_row`, as the coverage map reads them.
#![allow(non_snake_case)]

use app::fpc;
use app::models::theme::{Section, SectionTranslation};
use app::support::{core, translator};
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::route;

/// `SectionTypeEnum::STATIC_CONTENT->value`.
const STATIC_CONTENT: &str = "static_content";

/// `ThemeStorage::MEDIA_REFERENCE`.
const MEDIA_REFERENCE: &str = "__media__/";

/// `makeStaticContent($html, $css)`: the current channel given a static content section carrying
/// the markup provided.
async fn make_static_content(html: &str, css: &str) -> laravel::Result<Section> {
    let channel = core::load()
        .await?
        .current_channel()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    Section::query()
        .filter(Section::r#type.eq(STATIC_CONTENT))
        .delete()
        .await?;

    let theme_code = channel
        .theme
        .clone()
        .filter(|theme| !theme.is_empty())
        .unwrap_or_else(|| "default".to_owned());

    let section = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: theme_code,
        r#type: STATIC_CONTENT,
        status: true,
    })
    .await?;

    create!(SectionTranslation {
        section_id: section.id,
        locale: translator::locale(),
        options: json!({ "html": html, "css": css }),
    })
    .await?;

    Ok(section)
}

/// `beforeEach`: the page cache switched off and emptied, and the default disk faked.
async fn before_each() -> laravel::Result<FakeDisk> {
    fpc::enable(false);
    fpc::clear().await?;

    storage::fake("public")
}

// Media In Static Content

#[laravel::test]
async fn should_resolve_a_media_reference_in_the_markup_to_the_url_it_is_served_from(
    app: Application,
) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_static_content(
        &format!("<img data-src=\"{MEDIA_REFERENCE}themes/default/sections/1/a.webp\" alt=\"\">"),
        "",
    )
    .await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html("data-src=\"/storage/themes/default/sections/1/a.webp\"")
        .assert_dont_see_html(MEDIA_REFERENCE);
    Ok(())
}

#[laravel::test]
async fn should_resolve_a_media_reference_in_the_section_stylesheet(app: Application) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_static_content(
        "<div class=\"hero\"></div>",
        &format!(".hero{{background-image:url({MEDIA_REFERENCE}themes/default/sections/1/a.webp)}}"),
    )
    .await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html("url(/storage/themes/default/sections/1/a.webp)")
        .assert_dont_see_html(MEDIA_REFERENCE);
    Ok(())
}

async fn should_render_every_spelling_a_section_has_ever_recorded(
    app: Application,
    authored: &str,
) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_static_content(&format!("<img data-src=\"{authored}\" alt=\"\">"), "").await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html("data-src=\"/storage/themes/default/sections/1/a.webp\"");
    Ok(())
}

#[laravel::test]
async fn should_render_every_spelling_a_section_has_ever_recorded__dataset_reference(
    app: Application,
) -> laravel::Result<()> {
    should_render_every_spelling_a_section_has_ever_recorded(app, "__media__/themes/default/sections/1/a.webp").await
}

#[laravel::test]
async fn should_render_every_spelling_a_section_has_ever_recorded__dataset_addressed_from_the_site_root(
    app: Application,
) -> laravel::Result<()> {
    should_render_every_spelling_a_section_has_ever_recorded(app, "/storage/themes/default/sections/1/a.webp").await
}

#[laravel::test]
async fn should_render_every_spelling_a_section_has_ever_recorded__dataset_addressed_relative_to_the_page(
    app: Application,
) -> laravel::Result<()> {
    should_render_every_spelling_a_section_has_ever_recorded(app, "storage/themes/default/sections/1/a.webp").await
}

#[laravel::test]
async fn should_leave_markup_that_references_nothing_stored_exactly_as_it_was_authored(
    app: Application,
) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_static_content(
        "<img src=\"https://cdn.example.com/a.webp\" alt=\"\"><a href=\"/page/about-us\">About</a>",
        "",
    )
    .await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html("<img src=\"https://cdn.example.com/a.webp\" alt=\"\">")
        .assert_see_html("<a href=\"/page/about-us\">About</a>");
    Ok(())
}
