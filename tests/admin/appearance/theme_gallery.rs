//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/ThemeGalleryTest.php`.

use std::collections::HashSet;

use app::events::{ChannelUpdated, ChannelUpdating};
use app::models::core::Channel;
use app::models::theme::Section;
use app::support::core::{self, config};
use app::support::translator::trans;
use app::theme::theme_catalog::{self, STATUS_ACTIVE, STATUS_AVAILABLE, STATUS_INSTALLED};
use laravel::event;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{default_channel, theme_route};
use crate::support::{admin_session, login_as_admin, route};

/// `Channel::factory()->create(['theme' => $theme])`.
async fn channel_on(theme: &str) -> laravel::Result<Channel> {
    create!(Channel::factory() { theme: Some(theme.to_owned()) }).await
}

/// `Section::factory()->count($count)->create([...])`: customizations of the default theme on a
/// channel.
async fn customize(channel: &Channel, count: usize) -> laravel::Result<()> {
    for _ in 0..count {
        create!(Section::factory() {
            channel_id: channel.id,
            theme_code: Some("default".to_owned()),
        })
        .await?;
    }
    Ok(())
}

/// `route('admin.appearance.themes.impact', $code).'?channel_ids[]='.$channelId`.
fn impact_route(code: &str, channel_id: u32) -> String {
    format!(
        "{}?channel_ids[]={channel_id}",
        theme_route("admin.appearance.themes.impact", code, None)
    )
}

/// `$channel->fresh()->theme`.
async fn theme_of_fresh(channel: &Channel) -> laravel::Result<Option<String>> {
    Ok(Channel::find_or_fail(channel.id).await?.theme)
}

/// A catalog entry's string value.
fn string(theme: &Value, key: &str) -> String {
    theme[key].as_str().unwrap_or_default().to_owned()
}

/// `toMatch('/^[a-z0-9]+(-[a-z0-9]+)*$/')`.
fn is_well_formed_code(code: &str) -> bool {
    !code.is_empty()
        && code
            .split('-')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

// Gallery

#[laravel::test]
async fn should_render_the_theme_gallery(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.appearance.themes.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see(&trans("admin::app.appearance.themes.index.title", &[]))
        .assert_see("Default");
    Ok(())
}

// Catalog Status

#[laravel::test]
async fn should_mark_the_theme_a_channel_runs_as_active(_app: Application) -> laravel::Result<()> {
    let mut channel = default_channel().await?;

    update!(channel {
        theme: Some("default".to_owned())
    })
    .await?;

    let theme = theme_catalog::find("default")
        .await?
        .expect("the default theme is in the catalog");

    assert_eq!(theme["status"], json!(STATUS_ACTIVE));

    let active_on: Vec<Value> = theme["active_on"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|channel| channel["id"].clone())
        .collect();

    assert!(active_on.contains(&json!(channel.id)));
    Ok(())
}

#[laravel::test]
async fn should_list_catalog_themes_that_are_not_installed_as_available(_app: Application) -> laravel::Result<()> {
    let theme = theme_catalog::find("fashion").await?;

    assert!(theme.is_some());

    let theme = theme.unwrap_or_default();

    assert_eq!(theme["status"], json!(STATUS_AVAILABLE));

    assert_eq!(theme["is_installed"], json!(false));

    assert!(!theme["url"].is_null());
    Ok(())
}

#[laravel::test]
async fn should_sort_active_themes_ahead_of_purchasable_ones(_app: Application) -> laravel::Result<()> {
    let mut statuses: Vec<String> = Vec::new();

    for theme in theme_catalog::all().await? {
        let status = string(&theme, "status");

        if !statuses.contains(&status) {
            statuses.push(status);
        }
    }

    assert!([STATUS_ACTIVE, STATUS_INSTALLED].contains(&statuses[0].as_str()));

    assert_eq!(statuses.last().map(String::as_str), Some(STATUS_AVAILABLE));
    Ok(())
}

// Impact Report

#[laravel::test]
async fn should_report_how_many_customizations_a_theme_switch_would_leave_behind(
    app: Application,
) -> laravel::Result<()> {
    let channel = channel_on("default").await?;

    customize(&channel, 3).await?;

    let admin = login_as_admin().await?;

    let name = config::get("themes.shop.default.name").cloned().unwrap_or(Value::Null);

    app.get(impact_route("fashion", channel.id))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("impact.0.channel_id", channel.id)
        .assert_json_path("impact.0.current_theme", name)
        .assert_json_path("impact.0.customizations", 3);
    Ok(())
}

// Activation

#[laravel::test]
async fn should_activate_an_installed_theme_on_a_channel(app: Application) -> laravel::Result<()> {
    let channel = channel_on("something-else").await?;

    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "default", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [channel.id] }))
        .await
        .assert_ok();

    assert_eq!(theme_of_fresh(&channel).await?.as_deref(), Some("default"));
    Ok(())
}

#[laravel::test]
async fn should_announce_a_channel_update_so_the_channel_and_page_caches_are_dropped(
    app: Application,
) -> laravel::Result<()> {
    let channel = channel_on("something-else").await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "default", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [channel.id] }))
        .await
        .assert_ok();

    // `core.channel.update.before` and `core.channel.update.after`.
    events.assert_dispatched::<ChannelUpdating>();

    events.assert_dispatched::<ChannelUpdated>();
    Ok(())
}

#[laravel::test]
async fn should_read_back_the_newly_activated_theme_rather_than_a_cached_one(app: Application) -> laravel::Result<()> {
    let channel = channel_on("something-else").await?;

    // `app(ChannelRepository::class)->find($id)`: the channels are read through the core cache.
    core::load().await?;

    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "default", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [channel.id] }))
        .await
        .assert_ok();

    assert_eq!(
        core::load()
            .await?
            .channel_by_id(channel.id)
            .and_then(|channel| channel.theme.clone())
            .as_deref(),
        Some("default")
    );
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_activate_a_theme_that_is_not_installed(app: Application) -> laravel::Result<()> {
    let channel = channel_on("default").await?;

    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "fashion", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [channel.id] }))
        .await
        .assert_not_found();

    assert_eq!(theme_of_fresh(&channel).await?.as_deref(), Some("default"));
    Ok(())
}

#[laravel::test]
async fn should_reject_an_activation_without_a_valid_channel(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "default", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [99999] }))
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_activate_a_theme_on_several_channels_at_once(app: Application) -> laravel::Result<()> {
    let first = channel_on("something-else").await?;

    let second = channel_on("something-else").await?;

    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "default", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [first.id, second.id] }))
        .await
        .assert_ok();

    assert_eq!(theme_of_fresh(&first).await?.as_deref(), Some("default"));

    assert_eq!(theme_of_fresh(&second).await?.as_deref(), Some("default"));
    Ok(())
}

#[laravel::test]
async fn should_reject_an_activation_with_no_channel_selected(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.themes.activate", "default", None))
        .with_session(admin_session(&admin))
        .json(json!({ "channel_ids": [] }))
        .await
        .assert_unprocessable();
    Ok(())
}

// Impact Report

#[laravel::test]
async fn should_leave_a_channel_already_on_the_theme_out_of_the_impact_report(app: Application) -> laravel::Result<()> {
    let channel = channel_on("default").await?;

    customize(&channel, 2).await?;

    let admin = login_as_admin().await?;

    app.get(impact_route("default", channel.id))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("impact", 0);
    Ok(())
}

// Catalog Details

#[laravel::test]
async fn should_not_offer_a_buy_button_for_a_theme_with_no_store_page(_app: Application) -> laravel::Result<()> {
    let theme = theme_catalog::find("elvix").await?.unwrap_or_default();

    assert!(theme["url"].is_null());

    assert!(!theme["demo_url"].is_null());
    Ok(())
}

#[laravel::test]
async fn should_not_carry_a_price_which_the_store_page_is_the_source_of(_app: Application) -> laravel::Result<()> {
    for theme in theme_catalog::all().await? {
        assert!(
            ["price", "currency", "is_paid"]
                .iter()
                .all(|key| theme.get(key).is_none()),
            "{theme} carries a price"
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_carry_the_catalog_details_onto_every_marketplace_theme(_app: Application) -> laravel::Result<()> {
    let marketplace: Vec<Value> = theme_catalog::all()
        .await?
        .into_iter()
        .filter(|theme| theme["is_installed"] != json!(true))
        .collect();

    assert!(!marketplace.is_empty());

    for theme in marketplace {
        assert!(!string(&theme, "name").is_empty());

        assert!(!string(&theme, "description").is_empty());

        assert!(string(&theme, "screenshot").starts_with("https://"));

        assert!(string(&theme, "demo_url").starts_with("https://"));
    }
    Ok(())
}

#[laravel::test]
async fn should_serve_the_bundled_screenshot_of_an_installed_theme_from_the_admin_build(
    _app: Application,
) -> laravel::Result<()> {
    let theme = theme_catalog::find("default").await?.unwrap_or_default();

    let screenshot = string(&theme, "screenshot");

    assert!(screenshot.contains("themes/admin/panel/"));

    assert!(screenshot.ends_with(".jpg"));
    Ok(())
}

// Theme Codes

#[laravel::test]
async fn should_offer_each_marketplace_theme_under_the_code_its_package_registers(
    _app: Application,
) -> laravel::Result<()> {
    let codes: Vec<String> = theme_catalog::all()
        .await?
        .iter()
        .map(|theme| string(theme, "code"))
        .collect();

    for code in [
        "fashion",
        "breeze",
        "commercia",
        "adornments",
        "perfume",
        "electronic",
        "waggin",
    ] {
        assert!(codes.iter().any(|offered| offered == code), "{code} is offered");
    }

    for retired in [
        "ethereal-fashion",
        "vape-commerce",
        "quick-commerce",
        "jewellery-commerce",
        "velora-perfume",
    ] {
        assert!(!codes.iter().any(|offered| offered == retired), "{retired} is retired");
    }
    Ok(())
}

#[laravel::test]
async fn should_give_every_catalog_theme_a_single_well_formed_code(_app: Application) -> laravel::Result<()> {
    let codes: Vec<Value> = theme_catalog::entries()
        .iter()
        .map(|theme| theme.get("code").cloned().unwrap_or(Value::Null))
        .collect();

    let filled = codes
        .iter()
        .filter(|code| !code.is_null() && *code != &json!("") && *code != &json!(false))
        .count();

    assert_eq!(filled, codes.len());

    let mut seen = HashSet::new();
    let duplicates: Vec<&Value> = codes.iter().filter(|code| !seen.insert(code.to_string())).collect();

    assert!(duplicates.is_empty(), "duplicate codes: {duplicates:?}");

    for code in &codes {
        assert!(
            code.as_str().is_some_and(is_well_formed_code),
            "{code} is a well formed code"
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_list_every_theme_this_installation_registers_under_the_code_it_is_registered_with(
    _app: Application,
) -> laravel::Result<()> {
    let default = config::get("themes.shop-default")
        .and_then(Value::as_str)
        .unwrap_or_default();

    assert!(theme_catalog::is_installed(default));

    let codes: Vec<String> = config::get("themes.shop")
        .and_then(Value::as_object)
        .map(|themes| themes.keys().cloned().collect())
        .unwrap_or_default();

    for code in codes {
        let theme = theme_catalog::find(&code).await?;

        assert!(theme.is_some(), "{code} is in the catalog");

        assert_eq!(theme.unwrap_or_default()["is_installed"], json!(true));

        assert!(theme_catalog::is_installed(&code));
    }
    Ok(())
}

// Impact Report

#[laravel::test]
async fn should_name_the_channel_current_theme_in_the_impact_report_by_its_catalog_name(
    app: Application,
) -> laravel::Result<()> {
    let channel = channel_on("default").await?;

    customize(&channel, 1).await?;

    let admin = login_as_admin().await?;

    let name = theme_catalog::find("default")
        .await?
        .map(|theme| theme["name"].clone())
        .unwrap_or(Value::Null);

    app.get(impact_route("fashion", channel.id))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("impact.0.current_theme", name);
    Ok(())
}
