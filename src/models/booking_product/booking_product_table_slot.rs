//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProductTableSlot.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct BookingProductTableSlot {
    pub id: u64,
    pub booking_product_id: u32,
    pub price_type: String,
    #[default]
    pub guest_limit: i32,
    pub duration: i32,
    pub break_time: i32,
    pub prevent_scheduling_before: i32,
    pub same_slot_all_days: Option<bool>,
    pub slots: Option<serde_json::Value>,
    #[default]
    pub allow_slot_overlap: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
