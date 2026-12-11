//! Port of `packages/Webkul/Shop/tests/Feature/FooterLinksTest.php`.

// Dataset rows are named `case__dataset_row`, as the coverage map reads them.
#![allow(non_snake_case)]

use app::fpc;
use app::models::theme::{Section, SectionTranslation};
use app::support::{core, translator};
use laravel::model::create;
use laravel::storage;
use laravel::storage::FakeDisk;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::route;

/// `Section::FOOTER_LINKS`.
const FOOTER_LINKS: &str = "footer_links";

/// `makeFooterLinks($links)`: the current channel given a footer with the links provided.
async fn make_footer_links(links: Value) -> laravel::Result<Section> {
    let channel = core::load()
        .await?
        .current_channel()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    Section::query()
        .filter(Section::r#type.eq(FOOTER_LINKS))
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
        r#type: FOOTER_LINKS,
        status: true,
    })
    .await?;

    create!(SectionTranslation {
        section_id: section.id,
        locale: translator::locale(),
        options: json!({ "column_1": links }),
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

// Footer Links

#[laravel::test]
async fn should_resolve_a_footer_link_recorded_as_a_path_against_the_site_serving_the_request(
    app: Application,
) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_footer_links(json!([{ "url": "page/about-us", "title": "About Us" }])).await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html(&format!("href=\"{}\"", laravel::url::to("page/about-us")));
    Ok(())
}

async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(
    app: Application,
    url: &str,
) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_footer_links(json!([{ "url": url, "title": "Elsewhere" }])).await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html(&format!("href=\"{url}\""));
    Ok(())
}

#[laravel::test]
async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered__dataset_external_https(
    app: Application,
) -> laravel::Result<()> {
    should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(app, "https://facebook.com/bagisto").await
}

#[laravel::test]
async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered__dataset_external_http(
    app: Application,
) -> laravel::Result<()> {
    should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(app, "http://twitter.com/bagisto").await
}

#[laravel::test]
async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered__dataset_protocol_relative(
    app: Application,
) -> laravel::Result<()> {
    should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(app, "//cdn.example.com/promo").await
}

#[laravel::test]
async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered__dataset_mail_address(
    app: Application,
) -> laravel::Result<()> {
    should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(app, "mailto:hello@example.com").await
}

#[laravel::test]
async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered__dataset_phone_number(
    app: Application,
) -> laravel::Result<()> {
    should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(app, "tel:+1234567890").await
}

#[laravel::test]
async fn should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered__dataset_anchor(
    app: Application,
) -> laravel::Result<()> {
    should_leave_a_footer_link_to_somewhere_else_exactly_as_it_was_entered(app, "#top").await
}

#[laravel::test]
async fn should_render_internal_and_external_footer_links_side_by_side(app: Application) -> laravel::Result<()> {
    let _disk = before_each().await?;

    make_footer_links(json!([
        { "url": "page/about-us", "title": "About Us" },
        { "url": "https://facebook.com/bagisto", "title": "Facebook" },
    ]))
    .await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html(&format!("href=\"{}\"", laravel::url::to("page/about-us")))
        .assert_see_html("href=\"https://facebook.com/bagisto\"");
    Ok(())
}

#[laravel::test]
async fn should_still_resolve_a_footer_link_recorded_as_a_whole_url_before_links_became_paths(
    app: Application,
) -> laravel::Result<()> {
    let _disk = before_each().await?;

    let app_url = laravel::config().app.url.clone();

    make_footer_links(json!([{ "url": format!("{app_url}/page/about-us"), "title": "About Us" }])).await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html(&format!("href=\"{app_url}/page/about-us\""));
    Ok(())
}
