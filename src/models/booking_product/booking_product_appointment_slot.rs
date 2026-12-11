//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProductAppointmentSlot.php`.

use laravel::model::model;

#[model]
pub struct BookingProductAppointmentSlot {
    pub id: u64,
    pub booking_product_id: u32,
    pub duration: Option<i32>,
    pub break_time: Option<i32>,
    pub same_slot_all_days: Option<bool>,
    pub slots: Option<serde_json::Value>,
    #[default]
    pub allow_slot_overlap: bool,
}
