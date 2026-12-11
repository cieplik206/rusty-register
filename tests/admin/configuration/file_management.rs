//! Port of `packages/Webkul/Admin/tests/Feature/Configuration/FileManagementTest.php`.

#![allow(non_snake_case)]

use app::support::core;
use app::support::translator::trans;
use laravel::storage;
use laravel::testing::prelude::*;

use laravel::testing::TestResponse;
use serde_json::Value;

use crate::support::{
    ScreenAssertions, admin_session, login_as_admin, login_as_admin_with_permissions, page_text, route, route_with,
    set_config,
};

/// `useRemoteDisk()`: the application pointed at a remote disk, as choosing S3 or R2 in the admin
/// does. Laravel for Rust reads the disks once, when the application is built, so the test
/// application is built on it rather than reconfigured mid-test.
fn app_on_remote_disk() -> Application {
    app::testing::configure()
        .with_env("FILESYSTEM_DISK", "s3")
        .with_env("AWS_ACCESS_KEY_ID", "key")
        .with_env("AWS_SECRET_ACCESS_KEY", "secret")
        .with_env("AWS_DEFAULT_REGION", "us-east-1")
        .with_env("AWS_BUCKET", "bagisto")
        .with_env("AWS_ENDPOINT", "http://storage.invalid:9000")
        .with_env("AWS_USE_PATH_STYLE_ENDPOINT", "true")
        .create()
}

/// `config(['filesystems.default' => 's3'])`.
fn app_on_s3_disk() -> Application {
    app::testing::configure().with_env("FILESYSTEM_DISK", "s3").create()
}

/// `config(['filesystems.default' => 'r2'])`.
fn app_on_r2_disk() -> Application {
    app::testing::configure().with_env("FILESYSTEM_DISK", "r2").create()
}

/// `config(['filesystems.default' => 'public'])`.
fn app_on_public_disk() -> Application {
    app::testing::configure().with_env("FILESYSTEM_DISK", "public").create()
}

/// `route('admin.configuration.index', ['slug' => 'file_management', 'slug2' => $section])`.
fn file_management_section(section: &str) -> String {
    route_with(
        "admin.configuration.index",
        vec!["file_management".into(), section.into()],
    )
}

/// `trans('admin::app.configuration.index.file-management.general.settings.incomplete', ['driver' => $title])`.
/// What the page tells the storage-sync button: `storageSync` (whether the disk in use or the
/// chosen one can be synced, and whether the chosen one is still incomplete).
fn storage_sync(response: &TestResponse) -> Value {
    crate::support::page_props(response)["storageSync"].clone()
}

fn incomplete_notice(title: &str) -> String {
    trans(
        "admin::app.configuration.index.file-management.general.settings.incomplete",
        &[("driver", title)],
    )
}

// Configuration Pages On A Remote Disk

#[laravel::test(app = app_on_remote_disk)]
async fn should_open_a_configuration_section_whose_settings_have_never_been_saved(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(file_management_section("cloudflare_r2"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

async fn opens_a_file_management_section_while_a_remote_disk_is_chosen(
    app: Application,
    section: &str,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(file_management_section(section))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test(app = app_on_remote_disk)]
async fn should_open_every_file_management_section_while_a_remote_disk_is_chosen__general(
    app: Application,
) -> laravel::Result<()> {
    opens_a_file_management_section_while_a_remote_disk_is_chosen(app, "general").await
}

#[laravel::test(app = app_on_remote_disk)]
async fn should_open_every_file_management_section_while_a_remote_disk_is_chosen__amazon_s3(
    app: Application,
) -> laravel::Result<()> {
    opens_a_file_management_section_while_a_remote_disk_is_chosen(app, "amazon_s3").await
}

#[laravel::test(app = app_on_remote_disk)]
async fn should_open_every_file_management_section_while_a_remote_disk_is_chosen__cloudflare_r2(
    app: Application,
) -> laravel::Result<()> {
    opens_a_file_management_section_while_a_remote_disk_is_chosen(app, "cloudflare_r2").await
}

/// PHP passes `null` to `Storage::disk('s3')->url()` and expects a `TypeError`. A Rust disk's
/// `url` takes a `&str`, so a setting holding nothing can't reach it: the closest port resolves
/// the remote disk and asks it for a URL only through a path.
#[laravel::test(app = app_on_remote_disk)]
async fn should_not_ask_a_remote_disk_for_the_url_of_a_setting_that_holds_nothing(
    _app: Application,
) -> laravel::Result<()> {
    let disk = storage::disk("s3")?;

    let setting: Option<&str> = None;
    assert!(setting.map(|path| disk.url(path)).is_none());
    Ok(())
}

// Offering The Sync Only Where It Applies

async fn offers_the_sync_button(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(file_management_section("general"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok().assert_screen_shows("v-storage-sync");
    assert_eq!(
        storage_sync(&response)["driverSupportsSync"],
        json!(true),
        "the button shows"
    );
    Ok(())
}

#[laravel::test(app = app_on_s3_disk)]
async fn should_offer_the_sync_button_when_the_chosen_driver_can_be_copied_onto__s3(
    app: Application,
) -> laravel::Result<()> {
    offers_the_sync_button(app).await
}

#[laravel::test(app = app_on_r2_disk)]
async fn should_offer_the_sync_button_when_the_chosen_driver_can_be_copied_onto__r2(
    app: Application,
) -> laravel::Result<()> {
    offers_the_sync_button(app).await
}

#[laravel::test(app = app_on_s3_disk)]
async fn should_tie_the_sync_button_to_the_driver_on_screen_so_it_goes_as_soon_as_one_is_picked_that_cannot_be_synced_onto(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(file_management_section("general"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    // The storage-sync field binds the button's `depend-name` and `depend-value` to its own.
    let text = page_text(&response);
    assert!(text.contains(r#""depend_field_name":"file_management[general][settings][default_driver]""#));
    assert!(text.contains(r#""depend_field_value":"s3,r2""#));
    crate::support::assert_screen_source_contains(
        "Admin/Configuration/Edit",
        ":depend-name=\"partialScope.field?.getDependFieldName?.()\"",
    );
    Ok(())
}

#[laravel::test(app = app_on_public_disk)]
async fn should_leave_the_sync_button_out_while_the_files_are_served_from_the_site_itself(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(file_management_section("general"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_dont_see_html("v-storage-sync");
    Ok(())
}

async fn saves_the_chosen_driver(app: Application, driver: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let core = core::load().await?;
    let channel = core.default_channel().expect("a default channel");
    let locale = core
        .channel_default_locale(channel)
        .map(|locale| locale.code.clone())
        .unwrap_or_default();

    app.post(route_with(
        "admin.configuration.store",
        vec!["file_management".into(), "general".into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "locale": locale,
        "channel": channel.code,
        "file_management": {
            "general": {
                "settings": {
                    "default_driver": driver,
                },
            },
        },
    }))
    .await
    .assert_redirect();

    app.assert_database_has(
        "core_config",
        json!({ "code": "file_management.general.settings.default_driver", "value": driver }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_save_the_chosen_driver_whichever_one_it_is_now_that_the_sync_button_depends_on_it__public(
    app: Application,
) -> laravel::Result<()> {
    saves_the_chosen_driver(app, "public").await
}

#[laravel::test]
async fn should_save_the_chosen_driver_whichever_one_it_is_now_that_the_sync_button_depends_on_it__s3(
    app: Application,
) -> laravel::Result<()> {
    saves_the_chosen_driver(app, "s3").await
}

#[laravel::test]
async fn should_save_the_chosen_driver_whichever_one_it_is_now_that_the_sync_button_depends_on_it__r2(
    app: Application,
) -> laravel::Result<()> {
    saves_the_chosen_driver(app, "r2").await
}

// Saying The Chosen Driver Is Not In Use Yet

async fn says_the_chosen_remote_driver_is_not_in_use_yet(
    app: Application,
    driver: &str,
    title: &str,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    set_config(&[("file_management.general.settings.default_driver", json!(driver))]).await?;

    let response = app
        .get(file_management_section("general"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    let sync = storage_sync(&response);
    assert_eq!(sync["isIncomplete"], json!(true), "the notice shows");
    assert_eq!(
        trans(sync["chosenTitle"].as_str().unwrap_or_default(), &[]),
        title,
        "for the chosen driver"
    );
    response.assert_screen_shows(&incomplete_notice(title));
    Ok(())
}

#[laravel::test(app = app_on_public_disk)]
async fn should_say_the_chosen_remote_driver_is_not_in_use_yet_while_its_settings_are_incomplete__dataset_amazon_s3(
    app: Application,
) -> laravel::Result<()> {
    says_the_chosen_remote_driver_is_not_in_use_yet(app, "s3", "Amazon S3").await
}

#[laravel::test(app = app_on_public_disk)]
async fn should_say_the_chosen_remote_driver_is_not_in_use_yet_while_its_settings_are_incomplete__dataset_cloudflare_r2(
    app: Application,
) -> laravel::Result<()> {
    says_the_chosen_remote_driver_is_not_in_use_yet(app, "r2", "Cloudflare R2").await
}

#[laravel::test(app = app_on_s3_disk)]
async fn should_not_say_the_chosen_remote_driver_is_incomplete_once_it_is_the_one_in_use(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    set_config(&[("file_management.general.settings.default_driver", json!("s3"))]).await?;

    let response = app
        .get(file_management_section("general"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok().assert_screen_shows("v-storage-sync");
    // The notice shows only while the chosen driver is incomplete.
    assert_eq!(storage_sync(&response)["isIncomplete"], json!(false));
    assert!(!page_text(&response).contains(&incomplete_notice("Amazon S3")));
    Ok(())
}

// Who May Reach The Sync

#[laravel::test(app = app_on_public_disk)]
async fn should_let_a_role_granted_configuration_access_reach_the_sync_endpoints(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["configuration"]).await?;

    app.get(route("admin.configuration.file_management.sync_status"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();

    app.post(route("admin.configuration.file_management.sync"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_refuse_the_sync_endpoints_to_a_role_without_configuration_access(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.configuration.file_management.sync_status"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();

    app.post(route("admin.configuration.file_management.sync"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unauthorized();
    Ok(())
}

// The Storage Sync Endpoint

#[laravel::test(app = app_on_s3_disk)]
async fn should_report_the_count_of_files_the_configured_disk_is_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let public = storage::fake("public")?;

    let _s3 = storage::fake("s3")?;

    public.put("products/1/front.webp", "front").await?;

    app.get(route("admin.configuration.file_management.sync_status"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json(json!({ "pending": 1, "local": false, "unreachable": false }));
    Ok(())
}

#[laravel::test(app = app_on_public_disk)]
async fn should_answer_that_there_is_nothing_to_copy_when_the_local_disk_is_the_configured_one(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.configuration.file_management.sync_status"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json(json!({ "pending": 0, "local": true }));
    Ok(())
}

#[laravel::test(app = app_on_remote_disk)]
async fn should_say_the_disk_is_unreachable_rather_than_failing_when_it_cannot_be_listed(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.configuration.file_management.sync_status"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json(json!({ "unreachable": true }));
    Ok(())
}
