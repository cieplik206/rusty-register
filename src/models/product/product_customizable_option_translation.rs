//! Port of `packages/Webkul/Product/src/Models/ProductCustomizableOptionTranslation.php`.

use laravel::model::model;

#[model]
pub struct ProductCustomizableOptionTranslation {
    pub id: u32,
    pub locale: String,
    pub label: Option<String>,
    pub product_customizable_option_id: u32,
}
