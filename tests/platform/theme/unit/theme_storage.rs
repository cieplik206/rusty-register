//! Port of `Theme/tests/Unit/ThemeStorageTest.php`.
//!
//! `bagisto_theme_storage()` is the `theme_storage` module. Bagisto's default disk is `public`
//! (`FILESYSTEM_DISK=public`), so every test runs with that default; `Storage::url($path)` is the
//! default disk's URL and `url($path)` is `laravel::url::to`. Mocking `Storage::getAdapter()` to
//! something other than a local adapter becomes a default disk that is an S3 bucket whose public
//! URL is the one PHP's mocked `Storage::url` returns.
//!
//! `serveFromSubdirectory()` sets `app.url` and swaps in a request whose `SCRIPT_NAME` puts the
//! application under `/folder-1/bagisto/public`. Rust configuration is fixed when the application
//! is created, so each dataset row has its own application with that `APP_URL`, and the request
//! is booted into `core()` with the directory as its base URL. The public disk's URL follows from
//! its `/storage` mount rather than a configured `filesystems.disks.public.url`.
//! `request()->attributes->set(TemplateRegistry::PINNED_THEME, ...)` is `image_cache::pin_theme`.

use app::support::core::{self, RequestInfo, config};
use app::support::image_cache;
use app::support::theme_storage::{self, MEDIA_REFERENCE, SIZES};
use laravel::config::filesystems::{DiskConfig, S3Disk};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The application with Bagisto's default disk.
fn bagisto_app() -> Application {
    app::testing::configure().with_env("FILESYSTEM_DISK", "public").create()
}

/// The application whose default disk is not local: an S3 bucket served from its own host.
fn remote_disk_app() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config.filesystems.add_disk(
                "s3",
                S3Disk::new("bucket", "us-east-1").public_url("https://bucket.s3.amazonaws.com"),
            );
            config.filesystems.default = "s3".to_owned();
        })
        .create()
}

/// The two ways `app.url` is written when the application sits in a subdirectory.
macro_rules! app_url_in_a_subdirectory {
    ($name:ident, $app_url:expr) => {
        fn $name() -> Application {
            app::testing::configure()
                .with_env("FILESYSTEM_DISK", "public")
                .with_env("APP_URL", $app_url)
                .create()
        }
    };
}

app_url_in_a_subdirectory!(
    app_url_carries_the_directory,
    "http://127.0.0.1/folder-1/bagisto/public"
);
app_url_in_a_subdirectory!(app_url_carries_only_the_host, "http://127.0.0.1");

/// Serve the application from a directory below the document root, as a dev box maps it.
async fn serve_from_subdirectory() -> laravel::Result<()> {
    core::boot(RequestInfo {
        host: "127.0.0.1".to_owned(),
        path: "/".to_owned(),
        method: "GET".to_owned(),
        url: "http://127.0.0.1/folder-1/bagisto/public".to_owned(),
        full_url: "http://127.0.0.1/folder-1/bagisto/public/".to_owned(),
        base_url: "/folder-1/bagisto/public".to_owned(),
        ..RequestInfo::default()
    })
    .await?;

    Ok(())
}

/// `Storage::url($path)`.
async fn storage_url(path: &str) -> laravel::Result<String> {
    storage::default_disk()?.url(path).await
}

// ============================================================================
// Normalizing
// ============================================================================

fn reduces_a_stored_value(stored: Option<&str>, expected: Option<&str>) {
    assert_eq!(theme_storage::normalize(stored).as_deref(), expected);
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_bare_path() {
    reduces_a_stored_value(
        Some("themes/default/sections/1/a.webp"),
        Some("themes/default/sections/1/a.webp"),
    );
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_legacy_prefix() {
    reduces_a_stored_value(
        Some("storage/themes/default/sections/1/a.webp"),
        Some("themes/default/sections/1/a.webp"),
    );
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_leading_slash() {
    reduces_a_stored_value(
        Some("/storage/themes/default/sections/1/a.webp"),
        Some("themes/default/sections/1/a.webp"),
    );
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_absolute_url() {
    reduces_a_stored_value(
        Some("https://cdn.example.com/a.webp"),
        Some("https://cdn.example.com/a.webp"),
    );
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_empty() {
    reduces_a_stored_value(Some(""), None);
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_whitespace() {
    reduces_a_stored_value(Some("   "), None);
}

#[laravel::test(app = bagisto_app)]
async fn should_reduce_a_stored_value_to_the_path_it_names_on_the_disk__dataset_null() {
    reduces_a_stored_value(None, None);
}

// ============================================================================
// Resolving On A Local Disk
// ============================================================================

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_stored_path_through_the_configured_disk() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::url(Some("themes/default/sections/1/a.webp")).await?,
        Some(storage_url("themes/default/sections/1/a.webp").await?)
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_path_recorded_with_the_old_storage_prefix_to_the_same_url() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::url(Some("storage/themes/default/sections/1/a.webp")).await?,
        theme_storage::url(Some("themes/default/sections/1/a.webp")).await?
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_serve_resized_urls_from_the_image_cache_route_on_a_local_disk() -> laravel::Result<()> {
    let filesystems = &laravel::config().filesystems;

    assert!(matches!(
        filesystems.disks.get(&filesystems.default),
        Some(DiskConfig::Local(_))
    ));
    assert_eq!(
        theme_storage::resized_url(Some("themes/default/sections/1/a.webp"), "large").await?,
        Some(laravel::url::to("cache/large/themes/default/sections/1/a.webp"))
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_hand_back_every_size_alongside_the_original() -> laravel::Result<()> {
    let urls = theme_storage::image_urls(Some("themes/default/sections/1/a.webp"))
        .await?
        .expect("the image has urls");

    assert_eq!(urls.url, Some(storage_url("themes/default/sections/1/a.webp").await?));

    let sizes: Vec<&str> = urls.srcset.iter().map(|(size, _)| size.as_str()).collect();
    assert_eq!(sizes, SIZES);
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_an_absolute_url_alone_rather_than_resolving_it() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::url(Some("https://cdn.example.com/a.webp"))
            .await?
            .as_deref(),
        Some("https://cdn.example.com/a.webp")
    );
    assert_eq!(
        theme_storage::resized_url(Some("https://cdn.example.com/a.webp"), "large")
            .await?
            .as_deref(),
        Some("https://cdn.example.com/a.webp")
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_stored_video_the_same_way_it_resolves_an_image() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::url(Some("themes/default/sections/1/clip.mp4")).await?,
        Some(storage_url("themes/default/sections/1/clip.mp4").await?)
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_write_a_domain_free_url_into_authored_markup_so_custom_html_survives_a_move() -> laravel::Result<()> {
    let embedded = theme_storage::embed_url(Some("themes/default/sections/1/clip.mp4"))
        .await?
        .unwrap_or_default();

    assert_eq!(embedded, "/storage/themes/default/sections/1/clip.mp4");
    assert!(!embedded.contains(&laravel::config().app.url));
    assert!(!embedded.starts_with("http"));
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_write_the_same_markup_url_whichever_way_the_path_was_recorded() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::embed_url(Some("storage/themes/default/sections/1/a.webp")).await?,
        theme_storage::embed_url(Some("themes/default/sections/1/a.webp")).await?
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_an_absolute_url_alone_when_writing_it_into_markup() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::embed_url(Some("https://cdn.example.com/a.webp"))
            .await?
            .as_deref(),
        Some("https://cdn.example.com/a.webp")
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_nothing_when_no_path_was_recorded() -> laravel::Result<()> {
    assert_eq!(theme_storage::url(None).await?, None);
    assert_eq!(theme_storage::resized_url(Some(""), "large").await?, None);
    assert_eq!(theme_storage::image_urls(None).await?, None);
    Ok(())
}

// ============================================================================
// Resolving On A Remote Disk
// ============================================================================

#[laravel::test(app = remote_disk_app)]
async fn should_write_the_full_disk_url_into_markup_when_the_disk_is_not_local() -> laravel::Result<()> {
    assert_eq!(
        theme_storage::embed_url(Some("themes/default/sections/1/clip.mp4"))
            .await?
            .as_deref(),
        Some("https://bucket.s3.amazonaws.com/themes/default/sections/1/clip.mp4")
    );
    Ok(())
}

#[laravel::test(app = remote_disk_app)]
async fn should_still_offer_a_resized_copy_when_the_disk_is_not_local_which_the_cache_route_reads_through()
-> laravel::Result<()> {
    assert_eq!(
        theme_storage::resized_url(Some("themes/default/sections/1/a.webp"), "large").await?,
        Some(laravel::url::to("cache/large/themes/default/sections/1/a.webp"))
    );
    Ok(())
}

// ============================================================================
// Media References In Authored Markup
// ============================================================================

#[laravel::test(app = bagisto_app)]
async fn should_write_a_reference_rather_than_a_url_into_authored_markup() {
    assert_eq!(
        theme_storage::media_reference(Some("themes/default/sections/1/a.webp")),
        Some(format!("{MEDIA_REFERENCE}themes/default/sections/1/a.webp"))
    );
}

fn writes_the_same_reference(stored: &str) {
    assert_eq!(
        theme_storage::media_reference(Some(stored)),
        Some(format!("{MEDIA_REFERENCE}themes/default/sections/1/a.webp"))
    );
}

#[laravel::test(app = bagisto_app)]
async fn should_write_the_same_reference_whichever_way_the_path_was_recorded__dataset_bare_path() {
    writes_the_same_reference("themes/default/sections/1/a.webp");
}

#[laravel::test(app = bagisto_app)]
async fn should_write_the_same_reference_whichever_way_the_path_was_recorded__dataset_legacy_prefix() {
    writes_the_same_reference("storage/themes/default/sections/1/a.webp");
}

#[laravel::test(app = bagisto_app)]
async fn should_write_the_same_reference_whichever_way_the_path_was_recorded__dataset_leading_slash() {
    writes_the_same_reference("/storage/themes/default/sections/1/a.webp");
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_an_absolute_url_alone_rather_than_referencing_it() {
    assert_eq!(
        theme_storage::media_reference(Some("https://cdn.example.com/a.webp")).as_deref(),
        Some("https://cdn.example.com/a.webp")
    );
}

#[laravel::test(app = bagisto_app)]
async fn should_reference_nothing_when_no_path_was_recorded() {
    assert_eq!(theme_storage::media_reference(None), None);
    assert_eq!(theme_storage::media_reference(Some("")), None);
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_reference_in_markup_to_the_url_it_is_served_from() -> laravel::Result<()> {
    let markup = format!(r#"<img data-src="{MEDIA_REFERENCE}themes/default/sections/1/a.webp" alt="">"#);

    assert_eq!(
        theme_storage::resolve_markup(Some(&markup)).await?,
        r#"<img data-src="/storage/themes/default/sections/1/a.webp" alt="">"#
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_reference_inside_a_stylesheet() -> laravel::Result<()> {
    let css = format!(".hero{{background-image:url({MEDIA_REFERENCE}themes/default/sections/1/a.webp)}}");

    assert_eq!(
        theme_storage::resolve_markup(Some(&css)).await?,
        ".hero{background-image:url(/storage/themes/default/sections/1/a.webp)}"
    );
    Ok(())
}

async fn resolves_a_url_written_before_references(authored: &str) -> laravel::Result<()> {
    let markup = format!(r#"<img src="{authored}" alt="">"#);

    assert_eq!(
        theme_storage::resolve_markup(Some(&markup)).await?,
        r#"<img src="/storage/themes/default/sections/1/a.webp" alt="">"#
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_url_written_before_markup_kept_references__dataset_addressed_from_the_site_root()
-> laravel::Result<()> {
    resolves_a_url_written_before_references("/storage/themes/default/sections/1/a.webp").await
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_url_written_before_markup_kept_references__dataset_addressed_relative_to_the_page()
-> laravel::Result<()> {
    resolves_a_url_written_before_references("storage/themes/default/sections/1/a.webp").await
}

async fn resolves_a_url_written_before_references_in_a_stylesheet(authored: &str) -> laravel::Result<()> {
    assert_eq!(
        theme_storage::resolve_markup(Some(&format!(".hero{{background-image:url({authored})}}"))).await?,
        ".hero{background-image:url(/storage/themes/default/sections/1/a.webp)}"
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_url_written_before_markup_kept_references_inside_a_stylesheet__dataset_addressed_from_the_site_root()
-> laravel::Result<()> {
    resolves_a_url_written_before_references_in_a_stylesheet("/storage/themes/default/sections/1/a.webp").await
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_url_written_before_markup_kept_references_inside_a_stylesheet__dataset_addressed_relative_to_the_page()
-> laravel::Result<()> {
    resolves_a_url_written_before_references_in_a_stylesheet("storage/themes/default/sections/1/a.webp").await
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_a_storage_path_on_another_host_alone() -> laravel::Result<()> {
    let markup = r#"<img src="https://cdn.example.com/storage/themes/default/sections/1/a.webp" alt="">"#;

    assert_eq!(theme_storage::resolve_markup(Some(markup)).await?, markup);
    Ok(())
}

async fn leaves_markup_untouched(markup: &str) -> laravel::Result<()> {
    assert_eq!(theme_storage::resolve_markup(Some(markup)).await?, markup);
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_markup_without_a_reference_untouched__dataset_external_image() -> laravel::Result<()> {
    leaves_markup_untouched(r#"<img src="https://cdn.example.com/a.webp" alt="">"#).await
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_markup_without_a_reference_untouched__dataset_plain_link() -> laravel::Result<()> {
    leaves_markup_untouched(r#"<a href="/page/about-us">About</a>"#).await
}

#[laravel::test(app = bagisto_app)]
async fn should_leave_markup_without_a_reference_untouched__dataset_no_media_at_all() -> laravel::Result<()> {
    leaves_markup_untouched("<p>Nothing to resolve here.</p>").await
}

#[laravel::test(app = bagisto_app)]
async fn should_resolve_nothing_out_of_empty_markup() -> laravel::Result<()> {
    assert_eq!(theme_storage::resolve_markup(None).await?, "");
    assert_eq!(theme_storage::resolve_markup(Some("")).await?, "");
    Ok(())
}

// ============================================================================
// Serving From A Subdirectory
// ============================================================================

async fn resolves_a_stored_path_under_the_directory() -> laravel::Result<()> {
    serve_from_subdirectory().await?;

    assert_eq!(
        theme_storage::url(Some("themes/default/sections/1/a.webp"))
            .await?
            .as_deref(),
        Some("http://127.0.0.1/folder-1/bagisto/public/storage/themes/default/sections/1/a.webp")
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_resolve_a_stored_path_under_the_directory_the_application_is_served_from__dataset_app_url_carries_the_directory()
-> laravel::Result<()> {
    resolves_a_stored_path_under_the_directory().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_resolve_a_stored_path_under_the_directory_the_application_is_served_from__dataset_app_url_carries_only_the_host()
-> laravel::Result<()> {
    resolves_a_stored_path_under_the_directory().await
}

async fn resolves_a_resized_copy_under_the_directory() -> laravel::Result<()> {
    serve_from_subdirectory().await?;

    assert_eq!(
        theme_storage::resized_url(Some("themes/default/sections/1/a.webp"), "large")
            .await?
            .as_deref(),
        Some("http://127.0.0.1/folder-1/bagisto/public/cache/large/themes/default/sections/1/a.webp")
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_resolve_a_resized_copy_under_the_directory_the_application_is_served_from__dataset_app_url_carries_the_directory()
-> laravel::Result<()> {
    resolves_a_resized_copy_under_the_directory().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_resolve_a_resized_copy_under_the_directory_the_application_is_served_from__dataset_app_url_carries_only_the_host()
-> laravel::Result<()> {
    resolves_a_resized_copy_under_the_directory().await
}

async fn keeps_the_directory_in_a_markup_url() -> laravel::Result<()> {
    serve_from_subdirectory().await?;

    assert_eq!(
        theme_storage::embed_url(Some("themes/default/sections/1/a.webp"))
            .await?
            .as_deref(),
        Some("/folder-1/bagisto/public/storage/themes/default/sections/1/a.webp")
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_keep_the_directory_the_application_is_served_from_in_a_markup_url__dataset_app_url_carries_the_directory()
-> laravel::Result<()> {
    keeps_the_directory_in_a_markup_url().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_keep_the_directory_the_application_is_served_from_in_a_markup_url__dataset_app_url_carries_only_the_host()
-> laravel::Result<()> {
    keeps_the_directory_in_a_markup_url().await
}

async fn resolves_the_media_base_under_the_directory() -> laravel::Result<()> {
    serve_from_subdirectory().await?;

    assert_eq!(
        theme_storage::base().await?,
        "http://127.0.0.1/folder-1/bagisto/public/storage/"
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_resolve_the_media_base_the_editor_is_given_under_that_directory__dataset_app_url_carries_the_directory()
-> laravel::Result<()> {
    resolves_the_media_base_under_the_directory().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_resolve_the_media_base_the_editor_is_given_under_that_directory__dataset_app_url_carries_only_the_host()
-> laravel::Result<()> {
    resolves_the_media_base_under_the_directory().await
}

async fn resolves_a_reference_under_the_directory() -> laravel::Result<()> {
    serve_from_subdirectory().await?;

    let markup = format!(r#"<img data-src="{MEDIA_REFERENCE}themes/default/sections/1/a.webp" alt="">"#);

    assert_eq!(
        theme_storage::resolve_markup(Some(&markup)).await?,
        r#"<img data-src="/folder-1/bagisto/public/storage/themes/default/sections/1/a.webp" alt="">"#
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_resolve_a_reference_in_markup_under_the_directory_the_application_is_served_from__dataset_app_url_carri_63c39480()
-> laravel::Result<()> {
    resolves_a_reference_under_the_directory().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_resolve_a_reference_in_markup_under_the_directory_the_application_is_served_from__dataset_app_url_carri_0a749e79()
-> laravel::Result<()> {
    resolves_a_reference_under_the_directory().await
}

async fn resolves_a_url_written_before_references_under_the_directory() -> laravel::Result<()> {
    serve_from_subdirectory().await?;

    let markup = r#"<img src="/storage/themes/default/sections/1/a.webp" alt="">"#;

    assert_eq!(
        theme_storage::resolve_markup(Some(markup)).await?,
        r#"<img src="/folder-1/bagisto/public/storage/themes/default/sections/1/a.webp" alt="">"#
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_resolve_a_url_written_before_markup_kept_references_under_that_directory_too__dataset_app_url_carries_t_b3163927()
-> laravel::Result<()> {
    resolves_a_url_written_before_references_under_the_directory().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_resolve_a_url_written_before_markup_kept_references_under_that_directory_too__dataset_app_url_carries_o_947d1b4d()
-> laravel::Result<()> {
    resolves_a_url_written_before_references_under_the_directory().await
}

async fn keeps_a_reference_pointing_at_the_same_file() -> laravel::Result<()> {
    let reference = theme_storage::media_reference(Some("themes/default/sections/1/a.webp"));

    serve_from_subdirectory().await?;

    assert_eq!(
        theme_storage::media_reference(Some("themes/default/sections/1/a.webp")),
        reference
    );
    Ok(())
}

#[laravel::test(app = app_url_carries_the_directory)]
async fn should_keep_a_reference_pointing_at_the_same_file_however_the_application_is_served__dataset_app_url_carries_t_6356fab2()
-> laravel::Result<()> {
    keeps_a_reference_pointing_at_the_same_file().await
}

#[laravel::test(app = app_url_carries_only_the_host)]
async fn should_keep_a_reference_pointing_at_the_same_file_however_the_application_is_served__dataset_app_url_carries_o_8fbf10f4()
-> laravel::Result<()> {
    keeps_a_reference_pointing_at_the_same_file().await
}

// ============================================================================
// Image Cache Route
// ============================================================================

#[laravel::test(app = bagisto_app)]
async fn should_resolve_a_resized_copy_on_the_image_cache_route_the_store_configures() -> laravel::Result<()> {
    config::set("imagecache.route", json!("img/cache"));

    assert_eq!(
        theme_storage::resized_url(Some("themes/default/sections/1/a.webp"), "large").await?,
        Some(laravel::url::to("img/cache/large/themes/default/sections/1/a.webp"))
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_name_the_pinned_theme_in_a_resized_url_so_the_image_cache_cuts_it_as_that_theme_does()
-> laravel::Result<()> {
    config::set(
        "themes.shop.pinned",
        config::get("themes.shop.default").cloned().unwrap_or(Value::Null),
    );

    image_cache::pin_theme("pinned");

    assert_eq!(
        theme_storage::resized_url(Some("themes/default/sections/1/a.webp"), "large").await?,
        Some(laravel::url::to("cache/large@pinned/themes/default/sections/1/a.webp"))
    );
    Ok(())
}

#[laravel::test(app = bagisto_app)]
async fn should_offer_the_original_at_every_size_when_the_image_cache_route_is_off() -> laravel::Result<()> {
    config::set("imagecache.route", Value::Null);

    let srcset = theme_storage::image_urls(Some("themes/default/sections/1/a.webp"))
        .await?
        .expect("the image has urls")
        .srcset;

    let original = theme_storage::url(Some("themes/default/sections/1/a.webp")).await?;

    for size in SIZES {
        assert!(srcset.iter().any(|(key, _)| key == size), "no `{size}` url");
    }
    for (size, url) in &srcset {
        assert_eq!(url, &original, "the `{size}` url");
    }
    Ok(())
}
