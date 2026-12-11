//! Port of `Webkul\Product\ProductImage` (`product_image()`): the image URLs the storefront shows
//! for a product.

use serde_json::Value;

use crate::models::product::Product;
use crate::product::helpers;

/// Port of `ProductImage::getGalleryImages`: the cached image URLs and alt text of each of the
/// product's stored images, else a placeholder, else its parent's gallery.
pub async fn gallery_images(product: &Product) -> laravel::Result<Vec<Value>> {
    Ok(helpers::product_image::get_gallery_images(Some(product))
        .await?
        .into_iter()
        .map(Value::Object)
        .collect())
}
