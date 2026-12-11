//! Port of `packages/Webkul/Product/src/Models/ProductDownloadableSampleTranslation.php`.

use laravel::model::model;

#[model]
pub struct ProductDownloadableSampleTranslation {
    pub id: u32,
    pub product_downloadable_sample_id: u32,
    pub locale: String,
    pub title: Option<String>,
}
