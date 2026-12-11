//! Port of `packages/Webkul/GDPR/src/Models/GDPRDataRequest.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "gdpr_data_request")]
pub struct GDPRDataRequest {
    pub id: u32,
    pub customer_id: u32,
    pub email: String,
    pub status: String,
    pub r#type: String,
    pub message: String,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
