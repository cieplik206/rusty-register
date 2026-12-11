//! Port of `Core/tests/Unit/SupportedFilesystemEnumTest.php`.
//!
//! `config(['filesystems.default' => $disk])` is the test application's default disk.

use app::support::core::filesystem::SupportedFilesystem;
use laravel::testing::prelude::*;

macro_rules! with_default_disk {
    ($name:ident, $disk:literal) => {
        fn $name() -> Application {
            app::testing::configure()
                .with_config(|config, _| {
                    config.filesystems.default = $disk.to_owned();
                })
                .create()
        }
    };
}

with_default_disk!(app_on_the_public_disk, "public");
with_default_disk!(app_on_the_s3_disk, "s3");
with_default_disk!(app_on_the_r2_disk, "r2");
with_default_disk!(app_on_the_ftp_disk, "ftp");

// ============================================================================
// The Driver In Force
// ============================================================================

#[laravel::test(app = app_on_the_public_disk)]
async fn should_read_the_driver_from_the_filesystem_configuration__dataset_the_local_disk() {
    assert_eq!(SupportedFilesystem::current_driver(), SupportedFilesystem::Local);
}

#[laravel::test(app = app_on_the_s3_disk)]
async fn should_read_the_driver_from_the_filesystem_configuration__dataset_amazon_s3() {
    assert_eq!(SupportedFilesystem::current_driver(), SupportedFilesystem::S3);
}

#[laravel::test(app = app_on_the_r2_disk)]
async fn should_read_the_driver_from_the_filesystem_configuration__dataset_cloudflare_r2() {
    assert_eq!(SupportedFilesystem::current_driver(), SupportedFilesystem::R2);
}

#[laravel::test(app = app_on_the_ftp_disk)]
async fn should_fall_back_to_the_local_driver_when_the_configured_disk_is_not_one_it_manages() {
    assert_eq!(SupportedFilesystem::current_driver(), SupportedFilesystem::Local);
}

// ============================================================================
// Which Drivers Can Be Synced Onto
// ============================================================================

#[laravel::test]
async fn should_offer_to_copy_existing_files_onto_a_remote_driver__dataset_amazon_s3(_app: Application) {
    assert!(SupportedFilesystem::S3.supports_sync());
}

#[laravel::test]
async fn should_offer_to_copy_existing_files_onto_a_remote_driver__dataset_cloudflare_r2(_app: Application) {
    assert!(SupportedFilesystem::R2.supports_sync());
}

#[laravel::test]
async fn should_not_offer_to_copy_existing_files_onto_the_disk_they_are_already_on(_app: Application) {
    assert!(!SupportedFilesystem::Local.supports_sync());
}

#[laravel::test]
async fn should_list_the_drivers_worth_syncing_onto_as_the_configuration_screen_records_them(_app: Application) {
    assert_eq!(SupportedFilesystem::syncable(), vec!["s3", "r2"]);
}

// ============================================================================
// What A Driver Needs Before It Can Be Reached
// ============================================================================

#[laravel::test]
async fn should_name_the_settings_a_remote_driver_must_carry_before_it_is_selected__dataset_amazon_s3(
    _app: Application,
) {
    assert_eq!(
        SupportedFilesystem::S3.required_disk_settings(),
        vec!["key", "secret", "region", "bucket"]
    );
}

#[laravel::test]
async fn should_name_the_settings_a_remote_driver_must_carry_before_it_is_selected__dataset_cloudflare_r2(
    _app: Application,
) {
    assert_eq!(
        SupportedFilesystem::R2.required_disk_settings(),
        vec!["key", "secret", "bucket", "endpoint"]
    );
}

#[laravel::test]
async fn should_ask_nothing_of_the_local_disk_which_is_always_reachable(_app: Application) {
    assert_eq!(SupportedFilesystem::Local.required_disk_settings(), Vec::<&str>::new());
}
