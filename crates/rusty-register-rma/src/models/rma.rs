//! Port of `packages/Webkul/RMA/src/Models/RMA.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma")]
pub struct RMA {
    pub id: u32,
    pub order_id: u32,
    pub rma_status_id: Option<u32>,
    pub package_condition: Option<String>,
    pub information: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
