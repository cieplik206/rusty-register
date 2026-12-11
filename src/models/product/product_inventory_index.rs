//! Port of `packages/Webkul/Product/src/Models/ProductInventoryIndex.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "product_inventory_indices")]
pub struct ProductInventoryIndex {
    pub id: u32,
    #[default]
    pub qty: i32,
    pub product_id: u32,
    pub channel_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
