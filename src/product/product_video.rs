//! Port of `Webkul\Product\ProductVideo` (`product_video()`): the formats and size limit of
//! product videos.

use serde_json::{Value, json};

use crate::models::product::{Product, ProductVideo};
use crate::support::core;

/// Port of `ProductVideo::getVideos`: the product's videos whose files are still in storage, each
/// with its type and url.
pub async fn get_videos(product: Option<&Product>) -> laravel::Result<Vec<Value>> {
    let Some(product) = product else {
        return Ok(Vec::new());
    };

    let videos = ProductVideo::query()
        .filter(ProductVideo::product_id.eq(product.id))
        .order_by(ProductVideo::position)
        .get()
        .await?;

    let mut found = Vec::new();

    for video in videos {
        if !laravel::storage::exists(&video.path).await? {
            continue;
        }

        found.push(json!({
            "type": video.r#type,
            "video_url": laravel::storage::url(&video.path).await?,
        }));
    }

    Ok(found)
}

/// `ProductVideo::FORMATS`: each video extension with its mime type.
pub const FORMATS: [(&str, &str); 3] = [("mp4", "video/mp4"), ("mov", "video/quicktime"), ("webm", "video/webm")];

/// Port of `ProductVideo::getAllowedExtensions`: the extensions a product video may have, each
/// with its leading dot.
pub fn allowed_extensions() -> Vec<String> {
    FORMATS.iter().map(|(extension, _)| format!(".{extension}")).collect()
}

/// Port of `ProductVideo::getAllowedMimeTypes`.
pub fn allowed_mime_types() -> Vec<String> {
    FORMATS.iter().map(|(_, mime_type)| (*mime_type).to_owned()).collect()
}

/// Port of `ProductVideo::getMaxUploadSize`: the largest video a product takes, in kilobytes.
pub fn max_upload_size() -> u32 {
    let core = core::current();
    let configured = core.config_str("catalog.products.attribute.file_attribute_upload_size");
    let max_accepted = u32::try_from(core.max_upload_size()).unwrap_or(u32::MAX);

    max_upload_size_within(&configured, max_accepted)
}

/// The limit `ProductVideo::getMaxUploadSize` works out from the configured
/// `catalog.products.attribute.file_attribute_upload_size` (blank meaning 10240) and the largest
/// upload the server accepts (`core()->getMaxUploadSize()`), both in kilobytes.
pub fn max_upload_size_within(configured: &str, max_accepted: u32) -> u32 {
    let configured = if configured.is_empty() || configured == "0" {
        10240
    } else {
        php_int(configured)
    };

    configured.min(max_accepted)
}

/// PHP's `(int)` of a string: its leading digits, `0` without any.
fn php_int(text: &str) -> u32 {
    let digits: String = text.trim_start().chars().take_while(char::is_ascii_digit).collect();

    digits.parse().unwrap_or(if digits.is_empty() { 0 } else { u32::MAX })
}
