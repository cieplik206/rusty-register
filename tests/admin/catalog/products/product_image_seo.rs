//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/ProductImageSeoTest.php`.

use app::models::product::{Product, ProductImage, ProductImageTranslation};
use app::product::product_image;
use app::product::product_images;
use app::product::product_media::{MediaData, MediaFile, MediaUpload};
use app::support::translator::{self, trans};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

use crate::support::product::{create_simple_product, default_channel_code};
use crate::support::{ScreenAssertions, admin_session, fake, form_fields, login_as_admin, route, route_with};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `UploadedFile::fake()->image($name, $width, $height)`: an image named `$name`. PHP draws a JPEG
/// for a name that is not a known image extension; the framework's fake image is always a PNG.
fn fake_image(name: &str, width: u32, height: u32) -> Attachment {
    Attachment::fake_image("image.png", width, height).named(name)
}

/// `makeProductWithStoredImage()`: a simple product with one image whose file exists on the
/// storage disk.
async fn make_product_with_stored_image() -> laravel::Result<(Product, ProductImage)> {
    let product = create_simple_product(json!({})).await?;

    let path = format!("products/{}/hf83ndkq.webp", product.id);

    let bytes = fake_image("photo.png", 20, 20)
        .read(&laravel::config().app.base_path)
        .await?;
    storage::put(&path, app::image_cache::to_webp(&bytes)?).await?;

    let image = create!(ProductImage {
        product_id: product.id,
        r#type: "images",
        path: path,
        position: 1u32,
    })
    .await?;

    Ok((product, image))
}

/// `productUpdatePayload($product, $images)`: the payload that updates a product with the given
/// images.
async fn product_update_payload(product: &Product, images: Value) -> laravel::Result<Value> {
    let (name, short_description, description) = fake(|fake| (fake.words(3), fake.sentence(), fake.paragraph()));

    Ok(json!({
        "sku": product.sku,
        "url_key": product.attribute_value("url_key").await?,
        "name": name,
        "short_description": short_description,
        "description": description,
        "price": 100,
        "weight": 1,
        "channel": default_channel_code().await?,
        "locale": translator::locale(),
        "images": images,
    }))
}

/// `[$key => $value]`: a PHP array keyed by a media id.
fn keyed(key: impl ToString, value: Value) -> Value {
    let mut map = Map::new();
    map.insert(key.to_string(), value);
    Value::Object(map)
}

/// `['images' => ['files' => [...], 'meta' => [...]]]` as `ProductImageRepository::upload` reads it.
fn images_data(files: Vec<(String, MediaFile)>, meta: Value) -> MediaData {
    MediaData::from([("images".to_owned(), MediaUpload { files, meta })])
}

/// `$image->fresh()`.
async fn fresh_image(image: &ProductImage) -> laravel::Result<ProductImage> {
    ProductImage::find_or_fail(image.id).await
}

/// `$image->translate($locale)->alt_text`.
async fn alt_text(image: &ProductImage, locale: &str) -> laravel::Result<Option<String>> {
    Ok(ProductImageTranslation::query()
        .filter(ProductImageTranslation::product_image_id.eq(image.id))
        .filter(ProductImageTranslation::locale.eq(locale))
        .first()
        .await?
        .and_then(|translation| translation.alt_text))
}

/// `$product->fresh()->images->first()`: the product's first image by position.
async fn first_image(product: &Product) -> laravel::Result<ProductImage> {
    let image = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::position)
        .order_by(ProductImage::id)
        .first()
        .await?;

    Ok(image.expect("the product has an image"))
}

// Edit Page

#[laravel::test]
async fn product_editor_keeps_original_and_switches_preview_after_conversion(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;
    let (product, image) = make_product_with_stored_image().await?;
    let admin = login_as_admin().await?;
    let url = route_with("admin.catalog.products.edit", vec![product.id.into()]);
    let read = async || {
        let response = app.get(&url).with_session(admin_session(&admin)).await;
        response.assert_ok();
        crate::support::page_props(&response)["product"]["images"][0].clone()
    };
    let before = read().await;
    assert!(before["url"].is_string());
    assert_eq!(before["preview_url"], before["url"]);
    app::product::media_variants::generate(image.id).await?;
    let after = read().await;
    assert_eq!(after["url"], before["url"]);
    assert_ne!(after["preview_url"], after["url"]);
    assert!(after["preview_url"].as_str().unwrap().ends_with(".webp"));
    Ok(())
}

#[laravel::test]
async fn should_render_the_seo_drawer_on_the_product_edit_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let (product, _) = make_product_with_stored_image().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows("images[meta]")
        .assert_screen_shows(&trans("admin::app.components.media.images.seo.title", &[]))
        .assert_screen_shows(&trans("admin::app.components.media.images.seo.alt-text", &[]))
        .assert_screen_shows(&trans("admin::app.components.media.images.seo.file-name", &[]));
    Ok(())
}

#[laravel::test]
async fn should_not_render_the_seo_drawer_where_it_is_not_enabled(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.settings.channels.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_dont_see("images[meta]");
    Ok(())
}

// Saving Image Meta

#[laravel::test]
async fn should_save_the_alt_text_of_an_existing_image(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let (product, image) = make_product_with_stored_image().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            product_update_payload(
                &product,
                json!({
                    "files": keyed(image.id, json!("")),
                    "meta": keyed(image.id, json!({ "alt_text": "Blue running shoe from the side" })),
                }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    assert_eq!(
        alt_text(&image, &translator::locale()).await?.as_deref(),
        Some("Blue running shoe from the side")
    );
    Ok(())
}

#[laravel::test]
async fn should_rename_the_file_of_an_existing_image(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let (product, image) = make_product_with_stored_image().await?;

    let original_path = image.path.clone();

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            product_update_payload(
                &product,
                json!({
                    "files": keyed(image.id, json!("")),
                    "meta": keyed(image.id, json!({ "file_name": "Blue Running Shoe Side" })),
                }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let expected = format!("products/{}/blue-running-shoe-side.webp", product.id);

    assert_eq!(fresh_image(&image).await?.path, expected);

    disk.assert_exists(&expected).await;

    disk.assert_missing(&original_path).await;
    Ok(())
}

#[laravel::test]
async fn should_reject_an_alt_text_longer_than_the_column_allows(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let (product, image) = make_product_with_stored_image().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            product_update_payload(
                &product,
                json!({
                    "files": keyed(image.id, json!("")),
                    "meta": keyed(image.id, json!({ "alt_text": "a".repeat(256) })),
                }),
            )
            .await?,
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("images.meta.{}.alt_text", image.id)]);
    Ok(())
}

#[laravel::test]
async fn should_keep_the_alt_text_of_each_locale_apart(_app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let (product, image) = make_product_with_stored_image().await?;

    let payload = |alt_text: &str| {
        images_data(
            vec![(image.id.to_string(), MediaFile::Existing)],
            keyed(image.id, json!({ "alt_text": alt_text })),
        )
    };

    translator::set_locale("en");

    product_images::upload(&payload("Blue running shoe"), &product, "images").await?;

    translator::set_locale("fr");

    product_images::upload(&payload("Chaussure de course bleue"), &product, "images").await?;

    translator::set_locale("en");

    let image = fresh_image(&image).await?;

    assert_eq!(alt_text(&image, "en").await?.as_deref(), Some("Blue running shoe"));
    assert_eq!(
        alt_text(&image, "fr").await?.as_deref(),
        Some("Chaussure de course bleue")
    );
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_name_a_newly_picked_file_by_its_label_when_it_is_not_an_image(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    // `putJson` with an `UploadedFile` sends the file as multipart, expecting JSON back.
    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("images[files][image_0]", fake_image("image.php", 10, 10))
        .form(form_fields(json!({})))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("images.files.image_0", "The Image field")]);
    Ok(())
}

#[laravel::test]
async fn should_name_a_newly_uploaded_image_after_the_requested_file_name(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;

    product_images::upload(
        &images_data(
            vec![(
                "image_0".to_owned(),
                MediaFile::Upload(fake_image("DSC_0001.jpg", 20, 20)),
            )],
            json!({ "image_0": { "alt_text": "Blue running shoe", "file_name": "Blue Running Shoe" } }),
        ),
        &product,
        "images",
    )
    .await?;

    let image = first_image(&product).await?;

    assert_eq!(image.path, format!("products/{}/blue-running-shoe.png", product.id));
    assert_eq!(
        alt_text(&image, &translator::locale()).await?.as_deref(),
        Some("Blue running shoe")
    );

    disk.assert_exists(&image.path).await;
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_a_random_name_for_an_upload_without_a_requested_file_name(
    _app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;

    product_images::upload(
        &images_data(
            vec![(
                "image_0".to_owned(),
                MediaFile::Upload(fake_image("DSC_0001.jpg", 20, 20)),
            )],
            Value::Null,
        ),
        &product,
        "images",
    )
    .await?;

    let image = first_image(&product).await?;

    assert_eq!(image.file_name().chars().count(), 40);
    assert!(image.path.ends_with(".png"));
    Ok(())
}

// Storefront

#[laravel::test]
async fn should_expose_the_alt_text_to_the_storefront(_app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let (product, image) = make_product_with_stored_image().await?;

    create!(ProductImageTranslation {
        product_image_id: image.id,
        locale: translator::locale(),
        alt_text: Some("Blue running shoe from the side".to_owned()),
    })
    .await?;

    let gallery_images = product_image::gallery_images(&Product::find_or_fail(product.id).await?).await?;

    assert_eq!(gallery_images[0]["alt"], json!("Blue running shoe from the side"));
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_product_name_when_an_image_has_no_alt_text(_app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let (product, _) = make_product_with_stored_image().await?;

    let gallery_images = product_image::gallery_images(&Product::find_or_fail(product.id).await?).await?;

    assert_eq!(gallery_images[0]["alt"], product.attribute_value("name").await?);
    Ok(())
}

#[laravel::test]
async fn product_image_recipes_share_files_and_rebuild_a_missing_variant(_app: Application) -> laravel::Result<()> {
    use app::product::media_variants::{generate, sets, stored};
    let disk = fake_default_disk()?;
    let product = create_simple_product(json!({})).await?;
    let file = fake_image("photo.jpg", 96, 72);
    let source = file.read(&laravel::config().app.base_path).await?;
    let path = format!("products/{}/photo.png", product.id);
    disk.put(&path, source.clone()).await?;
    let image = create!(ProductImage {
        product_id: product.id,
        r#type: "images",
        path: path.clone(),
        position: 1u32
    })
    .await?;
    app::image_cache::configure(
        "themes.shop.compact.customize.media.recipes.thumb",
        json!({"fit":"crop","box_ratio":[1,1],"widths":[32],"quality":70}),
    );
    generate(image.id).await?;
    let media = stored(image.id, &path).await?.expect("backfilled image");
    let regular = sets(&media, "default").await?;
    let compact = sets(&media, "compact").await?;
    assert_eq!(regular["thumb"]["width"], 72);
    assert_eq!(compact["thumb"]["width"], 32);
    assert_eq!(regular["thumb"]["src"], regular["admin_thumb"]["src"]);
    assert_eq!(compact["tile"]["src"], regular["tile"]["src"]);
    assert_eq!(regular["gallery"]["width"], 96);
    assert_eq!(disk.get(&path).await?.as_ref(), &source[..]);
    let variant = &media.generated_conversions["v1-crop-32x32-q70"];
    let bytes = disk.get(variant).await?;
    assert_eq!(image::guess_format(&bytes).unwrap(), image::ImageFormat::WebP);
    assert_eq!(app::product::media_variants::dimensions(&bytes)?, [32, 32]);
    generate(image.id).await?;
    assert_eq!(
        stored(image.id, &path).await?.unwrap().generated_conversions,
        media.generated_conversions
    );
    disk.delete(variant).await?;
    generate(image.id).await?;
    let repaired = stored(image.id, &path).await?.unwrap();
    disk.assert_exists(&repaired.generated_conversions["v1-crop-32x32-q70"])
        .await;
    assert_eq!(repaired.id, media.id);
    Ok(())
}
