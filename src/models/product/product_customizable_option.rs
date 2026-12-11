//! Port of `packages/Webkul/Product/src/Models/ProductCustomizableOption.php`.

use laravel::model::model;

#[model]
pub struct ProductCustomizableOption {
    pub id: u32,
    pub product_id: u32,
    pub r#type: String,
    #[default]
    pub is_required: bool,
    pub max_characters: Option<String>,
    pub supported_file_extensions: Option<String>,
    #[default]
    pub sort_order: i32,
}
