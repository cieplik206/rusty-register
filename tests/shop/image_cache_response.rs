//! Port of `packages/Webkul/Shop/tests/Feature/ImageCacheResponseTest.php`.

#![allow(non_snake_case, reason = "dataset tests keep Pest's `__` before the dataset name")]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::image_cache::{
    self, BoxFuture, FilesystemOperationFailed, ImageDisk, ImageException, RemoteImages, UnprocessableImage,
    UnprocessableImageContext, UnreadableImage, UnreadableImageContext,
};
use app::models::core::Channel;
use app::support::core::config::admin_url;
use app::support::exceptions::{self, ExceptionsFake};
use app::support::{php, theme, translator};
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::fixtures::image_cache::{self as fixtures, UnreachableBucketAdapter, UnreadableFilesAdapter};
use crate::fixtures::images::{StorageDirectory, fake_image};
use crate::support::merge;

/// `truncatedPng()`: a png cut short, as a broken upload leaves it: it still reads as a png but
/// cannot be decoded.
async fn truncated_png() -> laravel::Result<Vec<u8>> {
    let mut png = fake_image("broken.png", 20, 10).await?;
    png.truncate(60);

    Ok(png)
}

/// `truncatedGif()`: a gif cut short after its header: it still reads as a gif but cannot be
/// decoded.
async fn truncated_gif() -> laravel::Result<Vec<u8>> {
    let mut gif = fake_image("broken.gif", 20, 10).await?;
    gif.truncate(20);

    Ok(gif)
}

/// `windowsIcon()`: a Windows icon holding a small png: the cache serves it as an original, but no
/// template can process it.
async fn windows_icon() -> laravel::Result<Vec<u8>> {
    let png = fake_image("icon.png", 1, 1).await?;
    let length = u32::try_from(png.len())?;

    let mut icon = Vec::new();
    for word in [0u16, 1, 1] {
        icon.extend(word.to_le_bytes());
    }
    icon.extend([1u8, 1, 0, 0]);
    icon.extend(1u16.to_le_bytes());
    icon.extend(32u16.to_le_bytes());
    icon.extend(length.to_le_bytes());
    icon.extend(22u32.to_le_bytes());
    icon.extend(png);

    Ok(icon)
}

/// `channelRunningTheme($code)`: a channel on its own host, running a storefront theme copied from
/// the default one under the code.
async fn channel_running_theme(code: &str) -> laravel::Result<Channel> {
    image_cache::configure(
        &format!("themes.shop.{code}"),
        merge(
            image_cache::configured("themes.shop.default"),
            json!({ "name": php::ucfirst(code) }),
        ),
    );

    create!(Channel::factory() {
        theme: code,
        hostname: format!("http://{code}.test"),
    })
    .await
}

/// `getOnChannel($channel, $path)`: requests a path on a channel's host. PHP clears the resolved
/// core first; each request here resolves the host's channel afresh.
async fn get_on_channel(app: &Application, channel: &Channel, path: &str) -> TestResponse {
    app.get(format!("{}/{path}", channel.hostname.as_deref().unwrap_or_default()))
        .await
}

/// `reportedUnprocessableImages()`: the details of each broken image reported so far, in the order
/// they were reported.
fn reported_unprocessable_images(reported: &ExceptionsFake) -> Vec<UnprocessableImageContext> {
    reported.reported(|exception: &UnprocessableImage| exception.context().clone())
}

/// The details a broken image is reported with.
fn context(template: &str, filename: &str, theme: &str, mime: &str) -> UnprocessableImageContext {
    UnprocessableImageContext {
        template: template.to_owned(),
        filename: filename.to_owned(),
        theme: Some(theme.to_owned()),
        mime: mime.to_owned(),
    }
}

/// `defaultDiskOn($adapterClass)`: replaces the default disk with one read through the adapter,
/// rooted outside the paths the image cache falls back to, so that only the disk can answer. PHP
/// roots it at a faked disk's directory and sets it with `Storage::set`; here it is rooted at a
/// testing directory and swapped in as the disk the image cache reads.
async fn default_disk_on<D: ImageDisk + 'static>(
    app: &Application,
    adapter: impl FnOnce(PathBuf) -> D,
) -> laravel::Result<(Arc<D>, StorageDirectory)> {
    let root = StorageDirectory::ensure(app, "framework/testing/disks/imagecache-responses").await?;

    let disk = Arc::new(adapter(root.path().to_path_buf()));

    app.swap_as(Arc::clone(&disk) as Arc<dyn ImageDisk>);

    Ok((disk, root))
}

/// `beforeEach`: `File::ensureDirectoryExists(storage_path('app/public/imagecache-responses'))`.
/// Dropping the directory is the `afterEach` that deletes it.
async fn before_each(app: &Application) -> laravel::Result<StorageDirectory> {
    fixtures::register();

    StorageDirectory::ensure(app, "app/public/imagecache-responses").await
}

// ============================================================================
// Serving Images
// ============================================================================

async fn serves_a_stored_image_as_its_own_image_type(app: &Application, template: &str) -> laravel::Result<()> {
    let files = before_each(app).await?;

    tokio::fs::write(files.join("source.png"), fake_image("source.png", 20, 10).await?).await?;

    if template == "small" {
        image_cache::controller::prepare_template("imagecache-responses/source.png", template, None).await?;
    }
    app.get(format!("/cache/{template}/imagecache-responses/source.png"))
        .await
        .assert_ok()
        .assert_header("Content-Type", "image/png")
        .assert_header("X-Content-Type-Options", "nosniff")
        .assert_header(
            "Content-Security-Policy",
            "default-src 'none'; style-src 'unsafe-inline'; sandbox",
        );

    Ok(())
}

#[laravel::test]
async fn should_serve_a_stored_image_as_its_own_image_type_which_the_browser_may_neither_sniff_nor_run__original(
    app: Application,
) -> laravel::Result<()> {
    serves_a_stored_image_as_its_own_image_type(&app, "original").await
}

#[laravel::test]
async fn should_serve_a_stored_image_as_its_own_image_type_which_the_browser_may_neither_sniff_nor_run__download(
    app: Application,
) -> laravel::Result<()> {
    serves_a_stored_image_as_its_own_image_type(&app, "download").await
}

#[laravel::test]
async fn should_serve_a_stored_image_as_its_own_image_type_which_the_browser_may_neither_sniff_nor_run__small(
    app: Application,
) -> laravel::Result<()> {
    serves_a_stored_image_as_its_own_image_type(&app, "small").await
}

#[laravel::test]
async fn should_serve_a_stored_windows_icon_as_an_original_icon(app: Application) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    tokio::fs::write(files.join("icon.ico"), windows_icon().await?).await?;

    let response = app.get("/cache/original/imagecache-responses/icon.ico").await;

    response.assert_ok();

    assert!(matches!(
        response.header("Content-Type"),
        Some("image/vnd.microsoft.icon" | "image/x-icon")
    ));

    Ok(())
}

// ============================================================================
// Refusing Other Files
// ============================================================================

const MARKUP_NAMED_AS_A_PHOTO: (&str, &str) = ("page.jpg", "<!DOCTYPE html><html><body>hello</body></html>");

const VECTOR_IMAGE_NAMED_AS_A_PICTURE: (&str, &str) =
    ("drawing.png", "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>");

const MARKUP_THE_SNIFFER_READS_AS_TEXT: (&str, &str) = ("notes.txt", "<body>hello</body>");

async fn does_not_serve_a_stored_file_that_is_not_an_image(
    app: &Application,
    template: &str,
    (name, contents): (&str, &str),
) -> laravel::Result<()> {
    let files = before_each(app).await?;

    tokio::fs::write(files.join(name), contents).await?;

    app.get(format!("/cache/{template}/imagecache-responses/{name}"))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__original_dataset_markup_2e34a018(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "original", MARKUP_NAMED_AS_A_PHOTO).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__original_dataset_vector_06e7ccb5(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "original", VECTOR_IMAGE_NAMED_AS_A_PICTURE).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__original_dataset_markup_df6ba93d(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "original", MARKUP_THE_SNIFFER_READS_AS_TEXT).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__download_dataset_markup_2c927c99(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "download", MARKUP_NAMED_AS_A_PHOTO).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__download_dataset_vector_e813c7f1(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "download", VECTOR_IMAGE_NAMED_AS_A_PICTURE).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__download_dataset_markup_13b6d2de(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "download", MARKUP_THE_SNIFFER_READS_AS_TEXT).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__small_dataset_markup_na_ae142c01(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "small", MARKUP_NAMED_AS_A_PHOTO).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__small_dataset_vector_im_388c282d(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "small", VECTOR_IMAGE_NAMED_AS_A_PICTURE).await
}

#[laravel::test]
async fn should_not_serve_a_stored_file_whose_contents_are_not_an_image_whatever_its_extension__small_dataset_markup_th_22c78b3c(
    app: Application,
) -> laravel::Result<()> {
    does_not_serve_a_stored_file_that_is_not_an_image(&app, "small", MARKUP_THE_SNIFFER_READS_AS_TEXT).await
}

// ============================================================================
// Channel Theme
// ============================================================================

#[laravel::test]
async fn should_render_the_error_page_of_a_missing_image_with_the_channel_theme(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let channel = channel_running_theme("store-theme").await?;

    theme::load_themes();

    get_on_channel(&app, &channel, "cache/large/imagecache-responses/missing.png")
        .await
        .assert_not_found();

    assert_eq!(theme::current_code().as_deref(), Some("store-theme"));

    Ok(())
}

#[laravel::test]
async fn should_render_the_error_page_of_a_missing_image_whose_path_holds_the_admin_segment_with_the_channel_theme(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    image_cache::configure("app.debug", json!(false));

    let channel = channel_running_theme("store-theme").await?;

    theme::clear_resolved_instance();

    let response = get_on_channel(
        &app,
        &channel,
        &format!(
            "cache/large/imagecache-responses/{}/missing.png",
            admin_url().trim_matches('/')
        ),
    )
    .await;

    response.assert_not_found();

    assert_eq!(theme::current_code().as_deref(), Some("store-theme"));
    assert!(
        response
            .text()
            .contains(&translator::trans("shop::app.errors.go-to-home", &[]))
    );
    assert!(!response.text().contains("themes/admin/"));

    Ok(())
}

#[laravel::test]
async fn should_leave_the_channel_theme_alone_for_an_image_it_finds(app: Application) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let channel = channel_running_theme("store-theme").await?;

    theme::load_themes();

    tokio::fs::write(files.join("source.png"), fake_image("source.png", 20, 10).await?).await?;

    image_cache::controller::prepare_template("imagecache-responses/source.png", "large", Some("store-theme")).await?;
    get_on_channel(&app, &channel, "cache/large/imagecache-responses/source.png")
        .await
        .assert_ok();

    assert_ne!(theme::current_code().as_deref(), Some("store-theme"));

    Ok(())
}

// ============================================================================
// Reporting Faults
// ============================================================================

#[laravel::test]
async fn should_report_a_stored_image_it_cannot_process_naming_the_image_the_template_and_the_theme(
    app: Application,
) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let reported = exceptions::fake();

    let channel = channel_running_theme("store-theme").await?;

    tokio::fs::write(files.join("broken.png"), truncated_png().await?).await?;

    assert!(
        image_cache::controller::prepare_template("imagecache-responses/broken.png", "small", Some("store-theme"))
            .await
            .is_err()
    );
    get_on_channel(&app, &channel, "cache/small/imagecache-responses/broken.png")
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &UnprocessableImage| {
        exception
            .message()
            .starts_with("Image [imagecache-responses/broken.png] could not be processed through template [small]: ")
    });

    reported.assert_reported_where(|exception: &UnprocessableImage| {
        *exception.context() == context("small", "imagecache-responses/broken.png", "store-theme", "image/png")
    });

    Ok(())
}

#[laravel::test]
async fn should_report_a_broken_image_cut_for_the_theme_its_url_names_under_that_theme(
    app: Application,
) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let reported = exceptions::fake();

    let channel = channel_running_theme("store-theme").await?;

    tokio::fs::write(files.join("broken.png"), truncated_png().await?).await?;

    assert!(
        image_cache::controller::prepare_template("imagecache-responses/broken.png", "small", Some("default"))
            .await
            .is_err()
    );
    get_on_channel(&app, &channel, "cache/small@default/imagecache-responses/broken.png")
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &UnprocessableImage| {
        *exception.context() == context("small", "imagecache-responses/broken.png", "default", "image/png")
    });

    Ok(())
}

#[laravel::test]
async fn should_name_the_kind_of_failure_in_the_report_when_the_failure_carries_no_message(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let exception = UnprocessableImage::new(
        "small",
        "imagecache-responses/broken.png",
        Some("default"),
        "image/png",
        fixtures::Error::default().into(),
    );

    assert_eq!(
        exception.message(),
        "Image [imagecache-responses/broken.png] could not be processed through template [small]: Error."
    );

    Ok(())
}

#[laravel::test]
async fn should_throttle_failures_of_different_kinds_apart_though_they_share_the_template_theme_and_type(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let decoding = UnprocessableImage::new(
        "small",
        "imagecache-responses/broken.png",
        Some("default"),
        "image/png",
        ImageException("Unable to decode.".to_owned()).into(),
    );

    let filtering = UnprocessableImage::new(
        "small",
        "imagecache-responses/broken.png",
        Some("default"),
        "image/png",
        fixtures::Error("The filter could not run.".to_owned()).into(),
    );

    assert_ne!(decoding.throttle_key(), filtering.throttle_key());

    Ok(())
}

#[laravel::test]
async fn should_report_a_broken_image_once_however_often_it_is_requested(app: Application) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let reported = exceptions::fake();

    tokio::fs::write(files.join("broken.png"), truncated_png().await?).await?;

    for _attempt in 1..=3 {
        assert!(
            image_cache::controller::prepare_template("imagecache-responses/broken.png", "small", Some("default"))
                .await
                .is_err()
        );
        app.get("/cache/small/imagecache-responses/broken.png")
            .await
            .assert_not_found();
    }

    assert_eq!(reported_unprocessable_images(&reported).len(), 1);

    Ok(())
}

#[laravel::test]
async fn should_report_a_broken_image_once_however_its_path_is_spelled(app: Application) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let reported = exceptions::fake();

    tokio::fs::write(files.join("broken.png"), truncated_png().await?).await?;

    for path in [
        "imagecache-responses/broken.png",
        "./imagecache-responses/broken.png",
        "imagecache-responses//broken.png",
    ] {
        assert!(
            image_cache::controller::prepare_template(path, "small", Some("default"))
                .await
                .is_err()
        );
        app.get(format!("/cache/small/{path}")).await.assert_not_found();
    }

    assert_eq!(reported_unprocessable_images(&reported).len(), 1);

    Ok(())
}

#[laravel::test]
async fn should_report_a_broken_image_again_through_another_template_as_another_type_or_on_another_theme(
    app: Application,
) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let reported = exceptions::fake();

    let first = channel_running_theme("first-theme").await?;

    let second = channel_running_theme("second-theme").await?;

    tokio::fs::write(files.join("broken.png"), truncated_png().await?).await?;

    tokio::fs::write(files.join("broken.gif"), truncated_gif().await?).await?;

    for (channel, path) in [
        (&first, "small/imagecache-responses/broken.png"),
        (&first, "medium/imagecache-responses/broken.png"),
        (&first, "small/imagecache-responses/broken.gif"),
        (&second, "small/imagecache-responses/broken.png"),
        (&first, "small/imagecache-responses/broken.png"),
    ] {
        let (template, file) = path.split_once('/').unwrap();
        assert!(
            image_cache::controller::prepare_template(file, template, channel.theme.as_deref())
                .await
                .is_err()
        );
        get_on_channel(&app, channel, &format!("cache/{path}"))
            .await
            .assert_not_found();
    }

    assert_eq!(
        reported_unprocessable_images(&reported),
        vec![
            context("small", "imagecache-responses/broken.png", "first-theme", "image/png"),
            context("medium", "imagecache-responses/broken.png", "first-theme", "image/png"),
            context("small", "imagecache-responses/broken.gif", "first-theme", "image/gif"),
            context("small", "imagecache-responses/broken.png", "second-theme", "image/png"),
        ]
    );

    Ok(())
}

async fn answers_what_is_not_a_broken_image_as_not_found(app: &Application, path: &str) -> laravel::Result<()> {
    let files = before_each(app).await?;

    let reported = exceptions::fake();

    tokio::fs::write(files.join("notes.png"), "Plain text, named as a picture.").await?;

    tokio::fs::write(files.join("icon.ico"), windows_icon().await?).await?;

    app.get(format!("/cache/{path}")).await.assert_not_found();

    reported.assert_nothing_reported();

    Ok(())
}

#[laravel::test]
async fn should_answer_a_request_anyone_may_make_for_something_that_is_not_a_broken_image_as_not_found_reporting_nothin_87990302(
    app: Application,
) -> laravel::Result<()> {
    answers_what_is_not_a_broken_image_as_not_found(&app, "small/imagecache-responses/missing.png").await
}

#[laravel::test]
async fn should_answer_a_request_anyone_may_make_for_something_that_is_not_a_broken_image_as_not_found_reporting_nothin_9f8c40ae(
    app: Application,
) -> laravel::Result<()> {
    answers_what_is_not_a_broken_image_as_not_found(&app, "small/imagecache-responses/notes.png").await
}

#[laravel::test]
async fn should_answer_a_request_anyone_may_make_for_something_that_is_not_a_broken_image_as_not_found_reporting_nothin_19f84810(
    app: Application,
) -> laravel::Result<()> {
    answers_what_is_not_a_broken_image_as_not_found(&app, "small/imagecache-responses/icon.ico").await
}

#[laravel::test]
async fn should_answer_a_request_anyone_may_make_for_something_that_is_not_a_broken_image_as_not_found_reporting_nothin_e558ebe9(
    app: Application,
) -> laravel::Result<()> {
    answers_what_is_not_a_broken_image_as_not_found(&app, "small/..").await
}

#[laravel::test]
async fn should_answer_a_request_anyone_may_make_for_something_that_is_not_a_broken_image_as_not_found_reporting_nothin_68c4fe78(
    app: Application,
) -> laravel::Result<()> {
    answers_what_is_not_a_broken_image_as_not_found(&app, "original/%2e%2e").await
}

#[laravel::test]
async fn should_answer_a_directory_published_beside_the_application_as_not_found_reporting_nothing(
    app: Application,
) -> laravel::Result<()> {
    let files = before_each(&app).await?;

    let reported = exceptions::fake();

    image_cache::configure("imagecache.paths", json!([files.join("published").to_string_lossy()]));

    tokio::fs::create_dir_all(files.join("published/folder")).await?;

    app.get("/cache/original/folder").await.assert_not_found();

    reported.assert_nothing_reported();

    Ok(())
}

// ============================================================================
// Unreadable Disks
// ============================================================================

#[laravel::test]
async fn should_report_an_image_the_disk_holds_but_cannot_read_answering_it_as_not_found(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let reported = exceptions::fake();

    let (disk, _root) = default_disk_on(&app, UnreadableFilesAdapter::new).await?;

    disk.put("imagecache-responses/held.png", &fake_image("held.png", 20, 10).await?)
        .await?;

    app.get("/cache/original/imagecache-responses/held.png")
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &UnreadableImage| {
        matches!(exception.previous(), FilesystemOperationFailed::UnableToReadFile { .. })
    });

    let expected = UnreadableImageContext {
        disk: app.config().filesystems.default.clone(),
        path: "imagecache-responses/held.png".to_owned(),
        operation: FilesystemOperationFailed::OPERATION_READ.to_owned(),
    };

    reported.assert_reported_where(|exception: &UnreadableImage| *exception.context() == expected);

    Ok(())
}

#[laravel::test]
async fn should_report_a_disk_it_cannot_reach_answering_the_image_as_not_found(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let reported = exceptions::fake();

    let (_disk, _root) = default_disk_on(&app, UnreachableBucketAdapter::new).await?;

    app.get("/cache/small/imagecache-responses/source.png")
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &UnreadableImage| {
        matches!(
            exception.previous(),
            FilesystemOperationFailed::UnableToCheckFileExistence { .. }
        )
    });

    let expected = UnreadableImageContext {
        disk: app.config().filesystems.default.clone(),
        path: "imagecache-responses/source.png".to_owned(),
        operation: FilesystemOperationFailed::OPERATION_FILE_EXISTS.to_owned(),
    };

    reported.assert_reported_where(|exception: &UnreadableImage| *exception.context() == expected);

    Ok(())
}

#[laravel::test]
async fn should_report_a_disk_it_cannot_reach_once_however_many_images_are_requested(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let reported = exceptions::fake();

    let (_disk, _root) = default_disk_on(&app, UnreachableBucketAdapter::new).await?;

    for (index, template) in ["original", "download", "small"].into_iter().enumerate() {
        app.get(format!("/cache/{template}/imagecache-responses/image-{index}.png"))
            .await
            .assert_not_found();
    }

    assert_eq!(reported.reported(|_: &UnreadableImage| ()).len(), 1);

    Ok(())
}

#[laravel::test]
async fn should_answer_an_image_missing_from_a_disk_that_throws_its_failures_as_not_found_reporting_nothing(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let reported = exceptions::fake();

    // `Storage::fake(config: ['throw' => true])`: a faked disk has no throw setting of its own.
    let _disk = storage::fake(&app.config().filesystems.default)?;

    app.get("/cache/original/imagecache-responses/missing.png")
        .await
        .assert_not_found();

    reported.assert_nothing_reported();

    Ok(())
}

// ============================================================================
// Bagisto Logo
// ============================================================================

/// The controller's `fetchFromUrl`, partially mocked: counts each fetch and fails it.
#[derive(Default)]
struct FailingLogoFetches {
    fetches: AtomicUsize,
}

impl RemoteImages for FailingLogoFetches {
    fn fetch_from_url<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, laravel::Result<Vec<u8>>> {
        Box::pin(async move {
            self.fetches.fetch_add(1, Ordering::SeqCst);

            Err(laravel::Error::msg("The update server could not be reached."))
        })
    }
}

#[laravel::test]
async fn should_not_fetch_the_bagisto_logo_again_until_ten_minutes_after_a_fetch_fails(
    app: Application,
) -> laravel::Result<()> {
    let _files = before_each(&app).await?;

    let remote = Arc::new(FailingLogoFetches::default());

    app.swap_as(Arc::clone(&remote) as Arc<dyn RemoteImages>);

    app.get("/cache/logo/bagisto.png").await.assert_not_found();

    app.travel(9.minutes());

    app.get("/cache/logo/bagisto.png").await.assert_not_found();

    assert_eq!(remote.fetches.load(Ordering::SeqCst), 1);

    app.travel(1.minutes());

    app.get("/cache/logo/bagisto.png").await.assert_not_found();

    assert_eq!(remote.fetches.load(Ordering::SeqCst), 2);

    Ok(())
}

struct CountingFilter;
static FILTER_CALLS: AtomicUsize = AtomicUsize::new(0);

impl image_cache::Filter for CountingFilter {
    fn apply_filter(&self, image: image_cache::Image) -> laravel::Result<image_cache::Image> {
        FILTER_CALLS.fetch_add(1, Ordering::SeqCst);
        Ok(image.cover(12, 12))
    }
}
impl image_cache::Template for CountingFilter {
    const CLASS: &'static str = "TestsCountingImageFilter";
    fn make() -> laravel::Result<Self> {
        Ok(Self)
    }
}

#[laravel::test]
async fn cold_get_never_generates_a_missing_variant(app: Application) -> laravel::Result<()> {
    let dir = before_each(&app).await?;
    use image_cache::Template;
    image_cache::register_template::<CountingFilter>();
    image_cache::configure("imagecache.templates.counted", json!(CountingFilter::CLASS));
    let filename = format!("cold-{}.png", laravel::str::random(12));
    let path = format!("imagecache-responses/{filename}");
    tokio::fs::write(dir.join(&filename), fake_image(&filename, 32, 24).await?).await?;
    let url = format!("/cache/counted/{path}");
    app.get(&url).await.assert_not_found();
    app.get(&url).await.assert_not_found();
    assert_eq!(FILTER_CALLS.load(Ordering::SeqCst), 0);
    image_cache::controller::prepare_template(&path, "counted", None).await?;
    assert_eq!(FILTER_CALLS.load(Ordering::SeqCst), 1);
    app.get(&url).await.assert_ok();
    app.get(&url).await.assert_ok();
    assert_eq!(FILTER_CALLS.load(Ordering::SeqCst), 1);
    Ok(())
}
