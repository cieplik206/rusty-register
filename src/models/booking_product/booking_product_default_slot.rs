//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProductDefaultSlot.php`.

use laravel::model::model;

#[model]
pub struct BookingProductDefaultSlot {
    pub id: u64,
    pub booking_product_id: u32,
    pub booking_type: String,
    pub duration: Option<i32>,
    pub break_time: Option<i32>,
    pub slots: Option<serde_json::Value>,
    #[default]
    pub allow_slot_overlap: bool,
}
