//! Port of `packages/Webkul/Product/tests/Unit/ProductImageUrlsTest.php`.

use app::models::product::{Product, ProductImage};
use app::product::images::{self, PRODUCT_IMAGES};
use app::support::faker::lexify;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::fake;
use crate::support::product::{create_simple_product, fresh};

/// `config(['filesystems.default' => 's3'])`: an application storing its files on the `s3` disk.
fn app_storing_on_s3() -> Application {
    app::testing::configure()
        .with_envs([("FILESYSTEM_DISK", "s3")])
        .create()
}

/// `beforeEach`: the `s3` disk faked.
fn fake_s3() -> laravel::Result<storage::FakeDisk> {
    storage::fake("s3")
}

/// `UploadedFile::fake()->image('image.png', $width, $height)->getContent()`: a white PNG.
fn png(width: u32, height: u32) -> Vec<u8> {
    fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        png.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        let crc = png[start..].iter().fold(0xFFFF_FFFFu32, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                }
            })
        });
        png.extend_from_slice(&(!crc).to_be_bytes());
    }

    let mut raw = Vec::new();
    for _ in 0..height {
        raw.push(0u8);
        raw.extend(std::iter::repeat_n(0xFFu8, width as usize));
    }

    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(0xFFFF).collect();
    for (index, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(index + 1 == blocks.len()));
        let len = u16::try_from(block.len()).unwrap_or(u16::MAX);
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 0, 0, 0, 0]);

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// `productImageOnStoreDisk($product, $stored)`: an image of the product, with its file on the
/// store's disk unless `stored` is false.
async fn product_image_on_store_disk(product: &Product, stored: bool) -> laravel::Result<ProductImage> {
    let name = fake(|fake| lexify(fake, "????????"));
    let path = format!("products/{}/{name}.png", product.id);

    if stored {
        storage::put(&path, png(20, 20)).await?;
    }

    create!(ProductImage {
        product_id: product.id,
        r#type: "images",
        path: path,
        position: 1u32,
    })
    .await
}

/// `url('cache/<template>/<path>')`.
fn cache_url(template: &str, path: &str) -> String {
    laravel::url::to(&format!("/cache/{template}/{path}"))
}

// Remote Disk

#[laravel::test(app = app_storing_on_s3)]
async fn should_serve_the_urls_of_a_product_image_through_the_image_cache_when_the_store_keeps_its_files_on_a_remote_disk(
    _app: Application,
) -> laravel::Result<()> {
    let s3 = fake_s3()?;
    let product = create_simple_product(json!({})).await?;

    let image = product_image_on_store_disk(&product, true).await?;

    let gallery = images::gallery_images(&fresh(&product).await?).await?;
    let urls = &gallery[0];

    assert!(s3.exists(&image.path).await?);
    assert_eq!(urls["small_image_url"], cache_url("small", &image.path));
    assert_eq!(urls["medium_image_url"], cache_url("medium", &image.path));
    assert_eq!(urls["large_image_url"], cache_url("large", &image.path));
    assert_eq!(urls["original_image_url"], cache_url("original", &image.path));

    Ok(())
}

#[laravel::test(app = app_storing_on_s3)]
async fn should_list_only_the_product_images_whose_files_are_on_the_remote_disk(
    _app: Application,
) -> laravel::Result<()> {
    let _s3 = fake_s3()?;
    let product = create_simple_product(json!({})).await?;

    product_image_on_store_disk(&product, false).await?;

    let stored = product_image_on_store_disk(&product, true).await?;

    let gallery = images::gallery_images(&fresh(&product).await?).await?;

    assert_eq!(gallery.len(), 1);
    assert_eq!(gallery[0]["original_image_url"], cache_url("original", &stored.path));

    Ok(())
}

#[laravel::test(app = app_storing_on_s3)]
async fn should_read_a_cached_product_image_from_the_remote_disk(app: Application) -> laravel::Result<()> {
    use app::product::media_variants::{generate, sets, stored};

    let s3 = fake_s3()?;
    let product = create_simple_product(json!({})).await?;
    let image = product_image_on_store_disk(&product, true).await?;
    let urls = images::image_urls(&image.path, PRODUCT_IMAGES);
    let placeholder = app::product::helpers::product_image::get_placeholder_url("small").await?;
    app.get(&urls["small_image_url"]).await.assert_redirect_to(&placeholder);
    assert!(stored(image.id, &image.path).await?.is_none());

    generate(image.id).await?;
    let media = stored(image.id, &image.path).await?.expect("prepared image on S3");
    let variants = sets(&media, "default").await?;
    let thumb_url = variants["thumb"]["src"].as_str().expect("prepared thumbnail URL");
    app.get(&urls["small_image_url"]).await.assert_redirect_to(thumb_url);
    let path = &media.generated_conversions["v1-crop-20x20-q70"];
    let remote = storage::disk("s3")?;
    assert_eq!(remote.url(path).await?, thumb_url);
    let bytes = s3.get(path).await?;
    assert_eq!(image::guess_format(&bytes).unwrap(), image::ImageFormat::WebP);

    Ok(())
}

#[laravel::test(app = app_storing_on_s3)]
async fn should_keep_the_url_of_every_product_image_template_on_the_image_cache(
    _app: Application,
) -> laravel::Result<()> {
    let _s3 = fake_s3()?;

    let urls = images::image_urls("products/1/image.png", PRODUCT_IMAGES);

    for key in [
        "small_image_url",
        "medium_image_url",
        "large_image_url",
        "original_image_url",
    ] {
        assert!(urls.contains_key(key), "{urls:?}");
    }
    for url in urls.values() {
        assert!(url.starts_with(&laravel::url::to("/cache/")), "{url}");
    }

    Ok(())
}
