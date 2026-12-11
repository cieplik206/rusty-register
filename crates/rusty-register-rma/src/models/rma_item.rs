//! Port of `packages/Webkul/RMA/src/Models/RMAItem.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_items")]
pub struct RMAItem {
    pub id: u32,
    pub rma_id: Option<u32>,
    pub rma_reason_id: Option<u32>,
    pub order_item_id: Option<u32>,
    pub variant_id: Option<u32>,
    pub quantity: u32,
    pub resolution: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
