//! Port of `packages/Webkul/Product/src/Models/ProductImageTranslation.php`.

use laravel::model::model;

#[model]
pub struct ProductImageTranslation {
    pub id: u32,
    pub product_image_id: u32,
    pub locale: String,
    pub alt_text: Option<String>,
}
