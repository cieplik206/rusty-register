//! Port of `packages/Webkul/Attribute/src/Models/AttributeGroup.php`.

use laravel::model::model;

#[model]
pub struct AttributeGroup {
    pub id: u32,
    pub code: Option<String>,
    pub attribute_family_id: u32,
    pub name: String,
    #[default]
    pub column: i32,
    #[default]
    pub position: i32,
    #[default]
    pub is_user_defined: bool,
}
