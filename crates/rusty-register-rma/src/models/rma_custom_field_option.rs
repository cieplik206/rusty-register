//! Port of `packages/Webkul/RMA/src/Models/RMACustomFieldOption.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_custom_field_options")]
pub struct RMACustomFieldOption {
    pub id: u32,
    pub rma_custom_field_id: u32,
    pub name: Option<String>,
    pub value: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
