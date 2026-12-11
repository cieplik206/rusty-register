//! Port of `packages/Webkul/RMA/src/Models/RMAStatus.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_statuses")]
pub struct RMAStatus {
    pub id: u32,
    pub title: Option<String>,
    pub status: Option<bool>,
    pub color: Option<String>,
    pub default: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
