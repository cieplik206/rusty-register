//! Port of `packages/Webkul/Product/src/Models/ProductDownloadableSample.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ProductDownloadableSample {
    pub id: u32,
    pub product_id: u32,
    pub url: Option<String>,
    pub file: Option<String>,
    pub file_name: Option<String>,
    pub r#type: String,
    pub sort_order: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
