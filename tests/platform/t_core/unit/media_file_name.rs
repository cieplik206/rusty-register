//! Port of `Core/tests/Unit/MediaFileNameTest.php`.
//!
//! `MediaFileName::extension($upload)` takes the upload's client name and contents, which is what
//! `uploadedFileWithContents($name, $contents)` builds an upload from.

use std::hash::{BuildHasher, RandomState};
use std::path::Path;

use app::support::core::media_file_name::{self, FALLBACK_EXTENSION, MAX_LENGTH};
use laravel::http::client::Attachment;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;

/// `beforeEach`: `Storage::fake()` on the default disk.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `random_bytes($length)`.
fn random_bytes(length: usize) -> Vec<u8> {
    let state = RandomState::new();

    (0..length).map(|index| state.hash_one(index) as u8).collect()
}

// ============================================================================
// Sanitizing
// ============================================================================

#[laravel::test]
async fn should_slug_the_requested_name(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(
        media_file_name::sanitize(Some("Blue Running Shoe — Side")),
        "blue-running-shoe-side"
    );
    Ok(())
}

#[laravel::test]
async fn should_drop_any_directory_component_from_the_requested_name(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(media_file_name::sanitize(Some("../../../etc/passwd")), "passwd");
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_a_random_name_when_nothing_sluggable_is_left(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(media_file_name::sanitize(Some("!!!")).chars().count(), 40);
    assert_eq!(media_file_name::sanitize(None).chars().count(), 40);
    Ok(())
}

#[laravel::test]
async fn should_cap_the_length_of_the_requested_name(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(
        media_file_name::sanitize(Some(&"a".repeat(400))).chars().count(),
        MAX_LENGTH
    );
    Ok(())
}

// ============================================================================
// Resolving
// ============================================================================

#[laravel::test]
async fn should_keep_the_extension_dictated_by_the_caller_not_the_one_in_the_requested_name(
    _app: Application,
) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(
        media_file_name::resolve("products/1", Some("payload.php"), "webp").await?,
        "products/1/payload.webp"
    );
    Ok(())
}

#[laravel::test]
async fn should_suffix_the_name_when_the_resolved_path_is_already_taken(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    storage::put("products/1/blue-shoe.webp", "first").await?;

    assert_eq!(
        media_file_name::resolve("products/1", Some("blue-shoe"), "webp").await?,
        "products/1/blue-shoe-1.webp"
    );

    storage::put("products/1/blue-shoe-1.webp", "second").await?;

    assert_eq!(
        media_file_name::resolve("products/1", Some("blue-shoe"), "webp").await?,
        "products/1/blue-shoe-2.webp"
    );
    Ok(())
}

// ============================================================================
// Renaming
// ============================================================================

#[laravel::test]
async fn should_move_the_file_when_renaming(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let current = "products/1/hf83nd.webp";
    storage::put(current, "contents").await?;

    let renamed = media_file_name::rename(current, Some("Blue Shoe")).await?;

    assert_eq!(renamed, "products/1/blue-shoe.webp");
    assert_eq!(&storage::get(&renamed).await?[..], b"contents");

    disk.assert_missing(current).await;
    Ok(())
}

#[laravel::test]
async fn should_keep_the_current_path_when_the_requested_name_is_empty(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let current = "products/1/hf83nd.webp";
    storage::put(current, "contents").await?;

    assert_eq!(media_file_name::rename(current, None).await?, current);
    assert_eq!(media_file_name::rename(current, Some("")).await?, current);

    disk.assert_exists(current).await;
    Ok(())
}

#[laravel::test]
async fn should_keep_the_current_path_when_the_requested_name_resolves_to_the_current_one(
    _app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let current = "products/1/blue-shoe.webp";
    storage::put(current, "contents").await?;

    assert_eq!(media_file_name::rename(current, Some("blue-shoe")).await?, current);
    assert_eq!(media_file_name::rename(current, Some("Blue Shoe.webp")).await?, current);

    disk.assert_exists(current).await;
    Ok(())
}

#[laravel::test]
async fn should_keep_the_current_path_when_the_file_is_not_on_disk(_app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(
        media_file_name::rename("products/1/gone.webp", Some("blue-shoe")).await?,
        "products/1/gone.webp"
    );
    Ok(())
}

#[laravel::test]
async fn should_never_rename_a_file_out_of_its_own_directory(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let current = "products/1/hf83nd.webp";
    storage::put(current, "contents").await?;

    assert_eq!(
        media_file_name::rename(current, Some("../../evil")).await?,
        "products/1/evil.webp"
    );

    disk.assert_exists("products/1/evil.webp").await;
    Ok(())
}

// ============================================================================
// Upload Extensions
// ============================================================================

#[laravel::test]
async fn should_store_an_upload_under_the_extension_detected_from_its_contents(
    _app: Application,
) -> laravel::Result<()> {
    fake_default_disk()?;

    let png = Attachment::fake_image("photo.png", 10, 10).read(Path::new("")).await?;

    assert_eq!(media_file_name::extension("shell.php", &png), "png");
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_client_extension_when_the_contents_are_not_recognised_but_the_extension_is_allowed(
    _app: Application,
) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(media_file_name::extension("clip.mp4", &random_bytes(64)), "mp4");
    Ok(())
}

async fn never_stores_an_upload_outside_the_allowed_extensions(name: &str, contents: &str) -> laravel::Result<()> {
    fake_default_disk()?;

    assert_eq!(
        media_file_name::extension(name, contents.as_bytes()),
        FALLBACK_EXTENSION
    );
    Ok(())
}

#[laravel::test]
async fn should_never_store_an_upload_under_an_extension_outside_the_allowed_ones__dataset_a_page(
    _app: Application,
) -> laravel::Result<()> {
    never_stores_an_upload_outside_the_allowed_extensions("page.html", "<html><script>alert(1)</script></html>").await
}

#[laravel::test]
async fn should_never_store_an_upload_under_an_extension_outside_the_allowed_ones__dataset_a_script(
    _app: Application,
) -> laravel::Result<()> {
    never_stores_an_upload_outside_the_allowed_extensions("shell.php", "<?php echo 1;").await
}
