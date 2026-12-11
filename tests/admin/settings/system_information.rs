//! Port of `packages/Webkul/Admin/tests/Feature/Settings/SystemInformationTest.php`.

use app::admin::system_information::{self, Card, LANG};
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::set_config;

/// `SupportedFilesystemEnum::CONFIG_KEY`.
const CONFIG_KEY: &str = "file_management.general.settings.default_driver";

/// `config(['filesystems.default' => 'public'])`: the store's files served from the site itself
/// (`SupportedFilesystemEnum::LOCAL`).
fn app_on_local_disk() -> Application {
    app::testing::configure().with_env("FILESYSTEM_DISK", "public").create()
}

/// `config(['filesystems.default' => 's3'])` (`SupportedFilesystemEnum::S3`).
fn app_on_s3_disk() -> Application {
    app::testing::configure().with_env("FILESYSTEM_DISK", "s3").create()
}

/// `chooseStoreDisk($chosen)`: the disk chosen in the configuration, past the configuration
/// cache. The disk in effect is the test application's (`app_on_*_disk`).
async fn choose_store_disk(chosen: &str) -> laravel::Result<()> {
    set_config(&[(CONFIG_KEY, json!(chosen))]).await
}

/// `storageInformation()`: the storage card of the system information page.
async fn storage_information() -> laravel::Result<Option<Card>> {
    let heading = trans(&format!("{LANG}sections.storage"), &[]);

    Ok(system_information::columns()
        .await?
        .into_iter()
        .flatten()
        .find(|card| card.heading == heading))
}

/// `aboutLabel($key)`: the wording a system information row is read under.
fn about_label(key: &str) -> String {
    trans(&format!("{LANG}{key}"), &[])
}

/// `trans(SupportedFilesystemEnum::X->title())`.
fn driver_title(driver: &str) -> String {
    trans(
        &format!("admin::app.configuration.index.file-management.general.settings.drivers.{driver}"),
        &[],
    )
}

// Storage

#[laravel::test(app = app_on_local_disk)]
async fn should_report_whether_the_public_storage_link_is_in_place(_app: Application) -> laravel::Result<()> {
    choose_store_disk("public").await?;

    let card = storage_information().await?.expect("the page has a storage card");
    let entries = card.entries;

    // `file_exists(public_path('storage'))`.
    let linked = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("public/storage")
        .exists();

    assert!(entries.contains_key(&about_label("labels.link")));
    assert_eq!(entries[&about_label("labels.link")], Value::Bool(linked));
    Ok(())
}

#[laravel::test(app = app_on_local_disk)]
async fn should_report_local_storage_by_name_without_a_status(_app: Application) -> laravel::Result<()> {
    choose_store_disk("public").await?;

    let card = storage_information().await?.expect("the page has a storage card");

    assert_eq!(
        card.entries[&about_label("labels.driver")],
        json!(driver_title("local"))
    );
    assert!(!card.entries.contains_key(&about_label("labels.status")));
    assert!(card.health.is_empty());
    Ok(())
}

#[laravel::test(app = app_on_s3_disk)]
async fn should_report_a_remote_disk_as_available_while_it_is_the_disk_in_effect(
    _app: Application,
) -> laravel::Result<()> {
    choose_store_disk("s3").await?;

    let card = storage_information().await?.expect("the page has a storage card");

    assert_eq!(card.entries[&about_label("labels.driver")], json!(driver_title("s3")));
    assert_eq!(
        card.entries[&about_label("labels.status")],
        json!(about_label("statuses.available"))
    );
    assert_eq!(card.health[&about_label("labels.status")], json!("good"));
    Ok(())
}

#[laravel::test(app = app_on_local_disk)]
async fn should_report_a_remote_disk_as_not_available_while_another_disk_is_in_effect(
    _app: Application,
) -> laravel::Result<()> {
    choose_store_disk("r2").await?;

    let card = storage_information().await?.expect("the page has a storage card");

    assert_eq!(card.entries[&about_label("labels.driver")], json!(driver_title("r2")));
    assert_eq!(
        card.entries[&about_label("labels.status")],
        json!(about_label("values.not-available"))
    );
    assert_eq!(card.health[&about_label("labels.status")], json!("bad"));
    Ok(())
}
