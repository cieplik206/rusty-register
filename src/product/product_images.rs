//! Port of `Webkul\Product\Repositories\ProductImageRepository`.

use super::product_media::MediaData;
use crate::models::product::Product;

/// Port of `ProductImageRepository::upload` (`ProductMediaRepository::upload` over
/// `product_images`): stores the new files of `data[upload_file_type]` under the product's
/// directory, renames the kept ones and stores their alt text from their meta, and deletes the
/// images the form no longer lists.
pub async fn upload(data: &MediaData, product: &Product, upload_file_type: &str) -> laravel::Result<()> {
    super::product_media::upload("product_images", data, product, upload_file_type).await
}
