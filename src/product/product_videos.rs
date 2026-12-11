//! Port of `Webkul\Product\Repositories\ProductVideoRepository`.

use super::product_media::MediaData;
use crate::models::product::Product;

/// Port of `ProductVideoRepository::upload` (`ProductMediaRepository::upload` over
/// `product_videos`): stores the new files of `data[upload_file_type]` under the product's
/// directory, renames the kept ones from their meta, and deletes the videos the form no longer
/// lists.
pub async fn upload(data: &MediaData, product: &Product, upload_file_type: &str) -> laravel::Result<()> {
    super::product_media::upload("product_videos", data, product, upload_file_type).await
}
