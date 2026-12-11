//! Port of `packages/Webkul/RMA/src/Models/RMAImage.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_images")]
pub struct RMAImage {
    pub id: u32,
    pub rma_id: u32,
    pub path: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
