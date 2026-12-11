//! Port of `Core/tests/Unit/StorageSynchronizerTest.php`.
//!
//! The test application declares the `from` and `to` disks PHP fakes into existence.

use app::support::core::filesystem::storage_synchronizer;
use laravel::config::filesystems::LocalDisk;
use laravel::storage;
use laravel::testing::prelude::*;

fn app_with_sync_disks() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config.filesystems.add_disk("from", LocalDisk::new("storage/app/from"));
            config.filesystems.add_disk("to", LocalDisk::new("storage/app/to"));
        })
        .create()
}

/// Two disks standing in for the local one and the configured remote.
fn fake_storage_disks() -> laravel::Result<()> {
    storage::fake("from")?;

    storage::fake("to")?;

    Ok(())
}

// ============================================================================
// Copying Onto The Configured Disk
// ============================================================================

#[laravel::test(app = app_with_sync_disks)]
async fn should_copy_every_file_the_target_disk_does_not_have() -> laravel::Result<()> {
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "front").await?;
    storage::disk("from")?.put("category/2/banner.webp", "banner").await?;

    let summary = storage_synchronizer::sync(Some("from"), Some("to"), false).await?;

    assert_eq!(summary.total, 2);
    assert_eq!(summary.copied, 2);
    assert_eq!(summary.skipped, 0);
    assert_eq!(summary.failed, 0);

    assert_eq!(&storage::disk("to")?.get("products/1/front.webp").await?[..], b"front");
    assert_eq!(
        &storage::disk("to")?.get("category/2/banner.webp").await?[..],
        b"banner"
    );
    Ok(())
}

#[laravel::test(app = app_with_sync_disks)]
async fn should_leave_the_source_files_where_they_are() -> laravel::Result<()> {
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "front").await?;

    storage_synchronizer::sync(Some("from"), Some("to"), false).await?;

    assert!(storage::disk("from")?.exists("products/1/front.webp").await?);
    Ok(())
}

#[laravel::test(app = app_with_sync_disks)]
async fn should_pass_over_a_file_the_target_already_holds_rather_than_rewriting_it() -> laravel::Result<()> {
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "newer").await?;
    storage::disk("to")?
        .put("products/1/front.webp", "already there")
        .await?;

    let summary = storage_synchronizer::sync(Some("from"), Some("to"), false).await?;

    assert_eq!(summary.copied, 0);
    assert_eq!(summary.skipped, 1);
    assert_eq!(
        &storage::disk("to")?.get("products/1/front.webp").await?[..],
        b"already there"
    );
    Ok(())
}

#[laravel::test(app = app_with_sync_disks)]
async fn should_copy_nothing_on_a_second_run_so_an_interrupted_sync_is_resumed_by_repeating_it() -> laravel::Result<()>
{
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "front").await?;

    storage_synchronizer::sync(Some("from"), Some("to"), false).await?;

    let summary = storage_synchronizer::sync(Some("from"), Some("to"), false).await?;

    assert_eq!(summary.copied, 0);
    assert_eq!(summary.skipped, 1);
    Ok(())
}

#[laravel::test(app = app_with_sync_disks)]
async fn should_do_nothing_at_all_when_the_source_and_the_target_are_the_same_disk() -> laravel::Result<()> {
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "front").await?;

    let summary = storage_synchronizer::sync(Some("from"), Some("from"), false).await?;

    assert_eq!(summary.total, 0);
    assert_eq!(summary.copied, 0);
    Ok(())
}

// ============================================================================
// Reporting Without Writing
// ============================================================================

#[laravel::test(app = app_with_sync_disks)]
async fn should_report_what_it_would_copy_without_writing_anything_when_pretending() -> laravel::Result<()> {
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "front").await?;

    assert_eq!(
        storage_synchronizer::sync(Some("from"), Some("to"), true).await?.copied,
        1
    );
    assert!(!storage::disk("to")?.exists("products/1/front.webp").await?);
    Ok(())
}

#[laravel::test(app = app_with_sync_disks)]
async fn should_count_the_files_the_target_is_missing() -> laravel::Result<()> {
    fake_storage_disks()?;

    storage::disk("from")?.put("products/1/front.webp", "front").await?;
    storage::disk("from")?.put("products/1/back.webp", "back").await?;
    storage::disk("to")?.put("products/1/back.webp", "back").await?;

    assert_eq!(storage_synchronizer::pending(Some("from"), Some("to")).await?, 1);
    Ok(())
}
