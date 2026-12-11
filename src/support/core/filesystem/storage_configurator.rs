//! Port of `Webkul\Core\Filesystem\StorageConfigurator`: point the application at the disk the
//! admin chose, never leaving it on a remote disk missing the settings it needs.

use std::collections::HashMap;

use laravel::config::filesystems::{DiskConfig, Filesystems, S3Credentials, S3Disk};
use laravel::db::{self, col};

use super::SupportedFilesystem;

/// `S3_SETTINGS`: the recorded settings filling the `s3` disk.
const S3_SETTINGS: [(&str, &str); 7] = [
    ("file_management.amazon_s3.settings.key", "key"),
    ("file_management.amazon_s3.settings.secret", "secret"),
    ("file_management.amazon_s3.settings.region", "region"),
    ("file_management.amazon_s3.settings.bucket", "bucket"),
    ("file_management.amazon_s3.settings.url", "url"),
    ("file_management.amazon_s3.settings.endpoint", "endpoint"),
    (
        "file_management.amazon_s3.settings.use_path_style_endpoint",
        "use_path_style_endpoint",
    ),
];

/// `R2_SETTINGS`: the recorded settings filling the `r2` disk.
const R2_SETTINGS: [(&str, &str); 4] = [
    ("file_management.cloudflare_r2.settings.key", "key"),
    ("file_management.cloudflare_r2.settings.secret", "secret"),
    ("file_management.cloudflare_r2.settings.bucket", "bucket"),
    ("file_management.cloudflare_r2.settings.url", "url"),
];

type Settings = HashMap<String, Option<String>>;

/// `StorageConfigurator::configure()`, applied to the filesystems configuration it adjusts: the
/// recorded `file_management.*` settings fill the chosen disk, which becomes the default once it
/// is complete, and an incomplete remote default falls back to the local disk.
pub async fn configure(filesystems: &mut Filesystems) -> laravel::Result<()> {
    apply_chosen_disk(filesystems).await;

    leave_incomplete_disk(filesystems);

    Ok(())
}

/// `applyChosenDisk()`.
async fn apply_chosen_disk(filesystems: &mut Filesystems) {
    let Some(settings) = settings().await else {
        return;
    };

    let Some(chosen) = setting(&settings, SupportedFilesystem::CONFIG_KEY).filter(|chosen| chosen != "0") else {
        return;
    };

    let driver = SupportedFilesystem::from_config(&chosen);

    if !driver.is_available() {
        return;
    }

    match driver {
        SupportedFilesystem::S3 => configure_s3(filesystems, &settings),
        SupportedFilesystem::R2 => configure_r2(filesystems, &settings),
        SupportedFilesystem::Local => {}
    }

    if !is_configured(filesystems, driver) {
        return;
    }

    filesystems.default = driver.value().to_owned();
}

/// `configureS3($settings)`.
fn configure_s3(filesystems: &mut Filesystems, settings: &Settings) {
    for (code, key) in S3_SETTINGS {
        if let Some(value) = setting(settings, code) {
            set_disk_setting(filesystems, "s3", key, &value);
        }
    }
}

/// `configureR2($settings)`: the recorded settings, the endpoint of the account, and the region
/// and path style R2 takes.
fn configure_r2(filesystems: &mut Filesystems, settings: &Settings) {
    for (code, key) in R2_SETTINGS {
        if let Some(value) = setting(settings, code) {
            set_disk_setting(filesystems, "r2", key, &value);
        }
    }

    let account =
        setting(settings, "file_management.cloudflare_r2.settings.account_id").filter(|account| account != "0");

    if let Some(account) = account {
        set_disk_setting(
            filesystems,
            "r2",
            "endpoint",
            &format!("https://{account}.r2.cloudflarestorage.com"),
        );
    }

    set_disk_setting(filesystems, "r2", "region", "auto");
    set_disk_setting(filesystems, "r2", "use_path_style_endpoint", "1");
}

/// `config(['filesystems.disks.{disk}.{key}' => $value])` on an S3 disk, creating it when the
/// configuration has none.
fn set_disk_setting(filesystems: &mut Filesystems, disk: &str, key: &str, value: &str) {
    let entry = filesystems
        .disks
        .entry(disk.to_owned())
        .or_insert_with(|| DiskConfig::S3(S3Disk::new("", "")));

    let DiskConfig::S3(disk) = entry else {
        return;
    };

    match key {
        "key" => credentials(disk).access_key = value.to_owned(),
        "secret" => credentials(disk).secret_key = value.to_owned(),
        "region" => disk.region = value.to_owned(),
        "bucket" => disk.bucket = value.to_owned(),
        "url" => disk.public_url = Some(value.to_owned()),
        "endpoint" => disk.endpoint = Some(value.to_owned()),
        "use_path_style_endpoint" => disk.path_style = filter_validate_boolean(value),
        _ => {}
    }
}

fn credentials(disk: &mut S3Disk) -> &mut S3Credentials {
    disk.credentials.get_or_insert_with(|| S3Credentials {
        access_key: String::new(),
        secret_key: String::new(),
        session_token: None,
    })
}

/// `isConfigured($driver)`: whether the driver's disk carries every setting it needs.
fn is_configured(filesystems: &Filesystems, driver: SupportedFilesystem) -> bool {
    driver
        .required_disk_settings()
        .into_iter()
        .all(|setting| !php_empty(disk_setting(filesystems, driver.value(), setting).as_deref()))
}

/// `config('filesystems.disks.{disk}.{setting}')`.
fn disk_setting(filesystems: &Filesystems, disk: &str, setting: &str) -> Option<String> {
    let Some(DiskConfig::S3(disk)) = filesystems.disks.get(disk) else {
        return None;
    };

    match setting {
        "key" => disk
            .credentials
            .as_ref()
            .map(|credentials| credentials.access_key.clone()),
        "secret" => disk
            .credentials
            .as_ref()
            .map(|credentials| credentials.secret_key.clone()),
        "region" => Some(disk.region.clone()),
        "bucket" => Some(disk.bucket.clone()),
        "endpoint" => disk.endpoint.clone(),
        "url" => disk.public_url.clone(),
        _ => None,
    }
}

/// `leaveIncompleteDisk()`: a managed default disk missing a setting gives way to the local one.
fn leave_incomplete_disk(filesystems: &mut Filesystems) {
    let Some(driver) = SupportedFilesystem::try_from_value(&filesystems.default) else {
        return;
    };

    if is_configured(filesystems, driver) {
        return;
    }

    filesystems.default = SupportedFilesystem::default_driver().value().to_owned();
}

/// `settings()`: the recorded `file_management.*` values by code, or `None` when they can't be
/// read.
async fn settings() -> Option<Settings> {
    db::table("core_config")
        .select(["code", "value"])
        .filter(col("code").like(format!("{}%", SupportedFilesystem::CONFIG_PREFIX)))
        .get::<(String, Option<String>)>()
        .await
        .ok()
        .map(|rows| rows.into_iter().collect())
}

/// A recorded setting that is neither missing nor empty.
fn setting(settings: &Settings, code: &str) -> Option<String> {
    settings.get(code).cloned().flatten().filter(|value| !value.is_empty())
}

/// PHP's `empty()` of a configuration string.
fn php_empty(value: Option<&str>) -> bool {
    value.is_none_or(|value| value.is_empty() || value == "0")
}

/// `filter_var($value, FILTER_VALIDATE_BOOLEAN)`.
fn filter_validate_boolean(value: &str) -> bool {
    matches!(value.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes")
}
