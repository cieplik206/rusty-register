//! Port of `packages/Webkul/RMA/src/Models/RMACustomField.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_custom_fields")]
pub struct RMACustomField {
    pub id: u32,
    pub status: Option<bool>,
    pub code: String,
    pub label: Option<String>,
    pub r#type: Option<String>,
    pub is_required: Option<bool>,
    pub position: Option<i32>,
    pub input_validation: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
