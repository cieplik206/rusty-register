//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionRoutingTest.php`.

use app::models::theme::Section;
use app::support::core::config;
use app::support::routes::{self, Param};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{default_channel, theme_of, theme_route};
use crate::support::{ScreenAssertions, admin_session, assert_screen_source_contains, login_as_admin, route_with};

// Customize Screen

#[laravel::test]
async fn should_render_the_customize_screen_at_its_new_location(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    app.get(theme_route(
        "admin.appearance.sections.index",
        &theme_of(&channel),
        None,
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_see(&trans("admin::app.components.layouts.sidebar.sections", &[]));
    Ok(())
}

#[laravel::test]
async fn should_say_which_theme_the_listing_is_scoped_to(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = config::get("themes.shop.default.name")
        .and_then(Value::as_str)
        .unwrap_or_default();

    app.get(theme_route("admin.appearance.sections.index", "default", None))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see(name);
    Ok(())
}

// Retired Routes

#[laravel::test]
async fn should_no_longer_answer_on_the_settings_theme_urls(app: Application) -> laravel::Result<()> {
    for action in ["index", "store", "edit", "update", "delete"] {
        assert!(
            !routes::has(&format!("admin.settings.themes.{action}")),
            "admin.settings.themes.{action} is still named"
        );
    }

    let admin = login_as_admin().await?;

    app.get(format!("/{}/themes", config::admin_url()))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_no_longer_offer_a_section_picker_on_the_channel_form(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.settings.channels.edit", vec![channel.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_hides("id=\"theme\"");

    // The form links the themes page instead.
    assert_screen_source_contains(
        "Admin/Settings/Channels/Edit",
        "$route('admin.appearance.themes.index')",
    );
    Ok(())
}

// Theme Scoping

#[laravel::test]
async fn should_scope_the_section_listing_to_a_theme_when_one_is_requested(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some("default".to_owned()),
        name: "Belongs To Default",
    })
    .await?;

    create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some("some-other-theme".to_owned()),
        name: "Belongs To Another",
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(theme_route("admin.appearance.sections.index", "default", None))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("X-Requested-With", "XMLHttpRequest")
        .await
        .assert_ok()
        .assert_see("Belongs To Default")
        .assert_dont_see("Belongs To Another");
    Ok(())
}

#[laravel::test]
async fn should_list_the_sections_of_the_channel_current_theme(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    create!(Section::factory() {
        channel_id: channel.id,
        theme_code: channel.theme.clone(),
        name: "Belongs To Current Theme",
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(theme_route(
        "admin.appearance.sections.index",
        &theme_of(&channel),
        None,
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_see("Belongs To Current Theme");
    Ok(())
}

#[laravel::test]
async fn should_not_found_a_theme_this_installation_does_not_have(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(theme_route("admin.appearance.sections.index", "not-a-theme", None))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Navigation

#[laravel::test]
async fn should_nest_the_section_listing_under_its_theme(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        routes::path(
            "admin.appearance.sections.index",
            vec![Param::Named("code".to_owned(), "default".to_owned())],
        )?,
        "/admin/appearance/themes/default/sections"
    );
    Ok(())
}

#[laravel::test]
async fn should_not_offer_sections_in_the_sidebar(_app: Application) -> laravel::Result<()> {
    let keys: Vec<&str> = config::get("menu.admin")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item["key"].as_str())
        .collect();

    assert!(keys.contains(&"appearance.themes"));

    assert!(!keys.contains(&"appearance.sections"));
    Ok(())
}
