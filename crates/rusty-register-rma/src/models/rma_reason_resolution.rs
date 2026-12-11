//! Port of `packages/Webkul/RMA/src/Models/RMAReasonResolution.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_reason_resolutions")]
pub struct RMAReasonResolution {
    pub id: u32,
    pub rma_reason_id: u32,
    pub resolution_type: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
