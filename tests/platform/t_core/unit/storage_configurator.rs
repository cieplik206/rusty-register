//! Port of `Core/tests/Unit/StorageConfiguratorTest.php`.
//!
//! The Rust configuration can't be rewritten while the application runs, so
//! `StorageConfigurator::configure()` adjusts the filesystems configuration it is handed:
//! `config(['filesystems...' => ...])` builds that configuration, and `config('filesystems...')`
//! reads it back afterwards. A disk setting PHP leaves `null` is an empty string (bucket, region)
//! or no credentials.

use app::support::core::filesystem::storage_configurator;
use laravel::config::filesystems::{DiskConfig, Filesystems, S3Disk};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::set_config;

/// The application's filesystems, with the given default disk.
fn filesystems_defaulting_to(default: &str) -> Filesystems {
    let mut filesystems = laravel::config().filesystems.clone();
    filesystems.default = default.to_owned();

    filesystems
}

/// Point the s3 disk at the settings the environment would otherwise supply.
fn preset_s3_disk(
    filesystems: &mut Filesystems,
    key: Option<&str>,
    secret: Option<&str>,
    region: Option<&str>,
    bucket: Option<&str>,
) {
    let mut disk = S3Disk::new(bucket.unwrap_or_default(), region.unwrap_or_default());
    if let (Some(key), Some(secret)) = (key, secret) {
        disk = disk.credentials(key, secret);
    }

    filesystems.add_disk("s3", disk);
}

/// `config(['filesystems.disks.r2' => ['driver' => 's3', 'throw' => false]])`.
fn bare_r2_disk(filesystems: &mut Filesystems) {
    filesystems.add_disk("r2", S3Disk::new("", ""));
}

/// `config('filesystems.disks.s3.bucket')`.
fn s3_bucket(filesystems: &Filesystems) -> Option<&str> {
    match filesystems.disks.get("s3") {
        Some(DiskConfig::S3(disk)) => Some(disk.bucket.as_str()),
        _ => None,
    }
}

// ============================================================================
// Switching The Default Disk
// ============================================================================

#[laravel::test]
async fn should_switch_the_default_disk_once_every_setting_the_chosen_driver_needs_is_present(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("public");

    set_config(&[
        ("file_management.general.settings.default_driver", json!("s3")),
        ("file_management.amazon_s3.settings.key", json!("key")),
        ("file_management.amazon_s3.settings.secret", json!("secret")),
        ("file_management.amazon_s3.settings.region", json!("us-east-1")),
        ("file_management.amazon_s3.settings.bucket", json!("bagisto")),
    ])
    .await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "s3");
    assert_eq!(s3_bucket(&filesystems), Some("bagisto"));
    Ok(())
}

#[laravel::test]
async fn should_keep_serving_from_the_site_when_a_remote_disk_is_chosen_without_the_credentials_it_needs(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("public");

    preset_s3_disk(&mut filesystems, None, None, None, None);

    set_config(&[
        ("file_management.general.settings.default_driver", json!("s3")),
        ("file_management.amazon_s3.settings.key", json!("")),
        ("file_management.amazon_s3.settings.secret", json!("")),
        ("file_management.amazon_s3.settings.region", json!("")),
        ("file_management.amazon_s3.settings.bucket", json!("")),
    ])
    .await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "public");
    Ok(())
}

#[laravel::test]
async fn should_keep_serving_from_the_site_when_r2_is_chosen_without_a_bucket(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("public");

    bare_r2_disk(&mut filesystems);

    set_config(&[
        ("file_management.general.settings.default_driver", json!("r2")),
        ("file_management.cloudflare_r2.settings.key", json!("key")),
        ("file_management.cloudflare_r2.settings.secret", json!("secret")),
        ("file_management.cloudflare_r2.settings.account_id", json!("account")),
        ("file_management.cloudflare_r2.settings.bucket", json!("")),
    ])
    .await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "public");
    Ok(())
}

#[laravel::test]
async fn should_switch_to_a_remote_disk_the_environment_has_configured_even_when_the_admin_left_the_form_blank(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("public");

    preset_s3_disk(
        &mut filesystems,
        Some("env-key"),
        Some("env-secret"),
        Some("us-east-1"),
        Some("env-bucket"),
    );

    set_config(&[
        ("file_management.general.settings.default_driver", json!("s3")),
        ("file_management.amazon_s3.settings.key", json!("")),
        ("file_management.amazon_s3.settings.secret", json!("")),
        ("file_management.amazon_s3.settings.region", json!("")),
        ("file_management.amazon_s3.settings.bucket", json!("")),
    ])
    .await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "s3");
    assert_eq!(s3_bucket(&filesystems), Some("env-bucket"));
    Ok(())
}

#[laravel::test]
async fn should_keep_serving_from_the_site_when_s3_has_a_bucket_but_no_access_keys(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("public");

    preset_s3_disk(&mut filesystems, None, None, Some("us-east-1"), Some("bucket"));

    set_config(&[("file_management.general.settings.default_driver", json!("s3"))]).await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "public");
    Ok(())
}

// ============================================================================
// The Disk The Environment Names
// ============================================================================

#[laravel::test]
async fn should_leave_a_remote_disk_the_environment_names_when_it_is_missing_settings_and_nothing_is_chosen(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("s3");

    preset_s3_disk(
        &mut filesystems,
        Some("env-key"),
        Some("env-secret"),
        Some("us-east-1"),
        None,
    );

    set_config(&[("file_management.general.settings.default_driver", json!(""))]).await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "public");
    Ok(())
}

#[laravel::test]
async fn should_keep_a_complete_remote_disk_the_environment_names_when_nothing_is_chosen(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("s3");

    preset_s3_disk(
        &mut filesystems,
        Some("env-key"),
        Some("env-secret"),
        Some("us-east-1"),
        Some("env-bucket"),
    );

    set_config(&[("file_management.general.settings.default_driver", json!(""))]).await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "s3");
    Ok(())
}

#[laravel::test]
async fn should_leave_an_incomplete_remote_disk_the_environment_names_when_the_chosen_one_is_incomplete_too(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("s3");

    preset_s3_disk(&mut filesystems, None, None, Some("us-east-1"), None);

    bare_r2_disk(&mut filesystems);

    set_config(&[("file_management.general.settings.default_driver", json!("r2"))]).await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "public");
    Ok(())
}

#[laravel::test]
async fn should_leave_a_disk_the_store_does_not_manage_as_the_environment_set_it(
    _app: Application,
) -> laravel::Result<()> {
    let mut filesystems = filesystems_defaulting_to("local");

    set_config(&[("file_management.general.settings.default_driver", json!(""))]).await?;

    storage_configurator::configure(&mut filesystems).await?;

    assert_eq!(filesystems.default, "local");
    Ok(())
}
