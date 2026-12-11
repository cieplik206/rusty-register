//! Port of `packages/Webkul/Attribute/src/Models/AttributeOptionTranslation.php`.

use laravel::model::model;

#[model]
pub struct AttributeOptionTranslation {
    pub id: u32,
    pub attribute_option_id: u32,
    pub locale: String,
    pub label: Option<String>,
    pub swatch_alt: Option<String>,
}
