//! Port of `packages/Webkul/RMA/src/Models/RMAAdditionalField.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_additional_fields")]
pub struct RMAAdditionalField {
    pub id: u32,
    pub rma_id: Option<u32>,
    pub rma_custom_field_id: Option<u32>,
    pub value: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
