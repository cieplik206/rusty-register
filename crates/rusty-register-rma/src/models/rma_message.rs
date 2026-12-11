//! Port of `packages/Webkul/RMA/src/Models/RMAMessage.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_messages")]
pub struct RMAMessage {
    pub id: u32,
    pub rma_id: u32,
    pub message: String,
    pub attachment_path: Option<String>,
    pub attachment: Option<String>,
    pub is_admin: Option<bool>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
