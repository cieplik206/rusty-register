//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/ProductVideoSeoTest.php`.

use app::models::product::{Product, ProductVideo};
use app::product::product_media::{MediaData, MediaFile, MediaUpload};
use app::product::{product_video, product_videos};
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

use crate::support::product::create_simple_product;
use crate::support::{
    ScreenAssertions, admin_session, form_fields, login_as_admin, page_props, route_with, set_config,
};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `['videos' => ['files' => [...], 'meta' => [...]]]` as `ProductVideoRepository::upload` reads it.
fn videos_data(files: Vec<(String, MediaFile)>, meta: Value) -> MediaData {
    MediaData::from([("videos".to_owned(), MediaUpload { files, meta })])
}

/// `UploadedFile::fake()->create('VID_0001.mp4', 8, 'video/mp4')`.
fn fake_video() -> MediaFile {
    MediaFile::Upload(Attachment::fake("VID_0001.mp4", 8).mime("video/mp4"))
}

/// `$product->fresh()->videos->first()`: the product's first video by position.
async fn first_video(product: &Product) -> laravel::Result<ProductVideo> {
    let video = ProductVideo::query()
        .filter(ProductVideo::product_id.eq(product.id))
        .order_by(ProductVideo::position)
        .order_by(ProductVideo::id)
        .first()
        .await?;

    Ok(video.expect("the product has a video"))
}

// Edit Page

#[laravel::test]
async fn should_render_the_seo_drawer_on_the_product_videos_panel(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows("videos[meta]")
        .assert_screen_shows(&trans("admin::app.components.media.videos.seo.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_show_the_configured_limit_on_the_product_videos_panel(app: Application) -> laravel::Result<()> {
    set_config(&[("catalog.products.attribute.file_attribute_upload_size", json!(1024))]).await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    // The panel writes the limit the page hands it into the videos panel's line.
    assert_eq!(page_props(&response)["productVideoMaxSize"], json!(1024));
    response.assert_screen_shows(&trans(
        "admin::app.catalog.products.edit.videos.info",
        &[("size", "1024 KB")],
    ));
    Ok(())
}

// Upload Limit

/// `Core::shouldReceive('getConfigData')->andReturn($configured)` and
/// `Core::shouldReceive('getMaxUploadSize')->andReturn($php)`: the limit is worked out from the
/// two values the mocks return.
fn work_out_the_video_limit(configured: &str, php: u32, expected: u32) {
    assert_eq!(product_video::max_upload_size_within(configured, php), expected);
}

macro_rules! work_out_the_video_limit {
    ($($name:ident => ($configured:literal, $php:literal, $expected:literal)),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(_app: Application) -> laravel::Result<()> {
                work_out_the_video_limit($configured, $php, $expected);
                Ok(())
            }
        )+
    };
}

work_out_the_video_limit! {
    should_work_out_the_video_limit_from_the_configuration_and_what_php_accepts__dataset_nothing_configured_defaul_c533b70b => ("", 1048576, 10240),
    should_work_out_the_video_limit_from_the_configuration_and_what_php_accepts__dataset_a_configured_limit_above_b506ed37 => ("51200", 1048576, 51200),
    should_work_out_the_video_limit_from_the_configuration_and_what_php_accepts__dataset_a_configured_limit_below_6d838f7e => ("1024", 1048576, 1024),
    should_work_out_the_video_limit_from_the_configuration_and_what_php_accepts__dataset_nothing_configured_with_p_d9710b9b => ("", 2048, 2048),
    should_work_out_the_video_limit_from_the_configuration_and_what_php_accepts__dataset_a_configured_limit_php_do_ae5114ea => ("51200", 8192, 8192),
}

// Renaming

#[laravel::test]
async fn should_rename_an_existing_product_video_while_keeping_its_extension(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;

    let path = format!("products/{}/lk92mdow.mp4", product.id);

    storage::put(&path, "video-contents").await?;

    let video = create!(ProductVideo {
        product_id: product.id,
        r#type: "videos",
        path: path.clone(),
        position: 1u32,
    })
    .await?;

    let mut meta = Map::new();
    meta.insert(video.id.to_string(), json!({ "file_name": "Product Walkthrough" }));

    product_videos::upload(
        &videos_data(vec![(video.id.to_string(), MediaFile::Existing)], Value::Object(meta)),
        &product,
        "videos",
    )
    .await?;

    let expected = format!("products/{}/product-walkthrough.mp4", product.id);

    assert_eq!(ProductVideo::find_or_fail(video.id).await?.path, expected);

    disk.assert_exists(&expected).await;

    disk.assert_missing(&path).await;
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_say_a_picked_file_of_the_wrong_type_is_not_a_video(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let message = trans(
        "admin::app.components.media.videos.not-allowed-error",
        &[("types", &product_video::allowed_extensions().join(", "))],
    );

    // `putJson` with an `UploadedFile` sends the file as multipart, expecting JSON back.
    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            "videos[files][video_0]",
            Attachment::fake("clip.mp4", 1).mime("text/plain"),
        )
        .form(form_fields(json!({})))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("videos.files.video_0", &message)]);
    Ok(())
}

#[laravel::test]
async fn should_say_a_video_over_the_configured_limit_is_too_large_naming_the_limit(
    app: Application,
) -> laravel::Result<()> {
    set_config(&[("catalog.products.attribute.file_attribute_upload_size", json!(1024))]).await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            "videos[files][video_0]",
            Attachment::fake("clip.mp4", 1100).mime("video/mp4"),
        )
        .form(form_fields(json!({})))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[(
            "videos.files.video_0",
            "The Video may not be greater than 1024 kilobytes",
        )]);
    Ok(())
}

#[laravel::test]
async fn should_name_a_newly_uploaded_video_after_the_requested_file_name(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;

    product_videos::upload(
        &videos_data(
            vec![("image_0".to_owned(), fake_video())],
            json!({ "image_0": { "file_name": "Product Walkthrough" } }),
        ),
        &product,
        "videos",
    )
    .await?;

    let video = first_video(&product).await?;

    assert_eq!(video.path, format!("products/{}/product-walkthrough.mp4", product.id));

    disk.assert_exists(&video.path).await;
    Ok(())
}

#[laravel::test]
async fn should_not_attempt_to_store_alt_text_against_a_video(_app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;

    product_videos::upload(
        &videos_data(
            vec![("image_0".to_owned(), fake_video())],
            json!({ "image_0": { "alt_text": "ignored", "file_name": "Product Walkthrough" } }),
        ),
        &product,
        "videos",
    )
    .await?;

    let video = first_video(&product).await?;

    assert_eq!(video.path, format!("products/{}/product-walkthrough.mp4", product.id));
    assert_eq!(video.file_name(), "product-walkthrough");
    Ok(())
}
