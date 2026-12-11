//! Port of `packages/Webkul/Attribute/src/Models/AttributeTranslation.php`.

use laravel::model::model;

#[model]
pub struct AttributeTranslation {
    pub id: u32,
    pub attribute_id: u32,
    pub locale: String,
    pub name: Option<String>,
}
