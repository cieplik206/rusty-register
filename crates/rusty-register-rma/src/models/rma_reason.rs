//! Port of `packages/Webkul/RMA/src/Models/RMAReason.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_reasons")]
pub struct RMAReason {
    pub id: u32,
    pub title: String,
    pub status: Option<bool>,
    #[default]
    pub position: i32,
    #[default]
    pub is_admin: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
