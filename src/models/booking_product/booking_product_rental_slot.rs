//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProductRentalSlot.php`.

use laravel::model::model;
use laravel::numeric::Decimal;

#[model]
pub struct BookingProductRentalSlot {
    pub id: u64,
    pub booking_product_id: u32,
    pub renting_type: String,
    pub daily_price: Option<Decimal>,
    pub hourly_price: Option<Decimal>,
    pub same_slot_all_days: Option<bool>,
    pub slots: Option<serde_json::Value>,
}
