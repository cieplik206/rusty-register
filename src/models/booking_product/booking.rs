//! Port of `packages/Webkul/BookingProduct/src/Models/Booking.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Booking {
    pub id: u64,
    pub product_id: Option<u32>,
    pub order_item_id: Option<u32>,
    pub order_id: Option<u32>,
    pub qty: Option<i32>,
    pub from: Option<i32>,
    pub to: Option<i32>,
    #[default]
    pub allow_cancellation: bool,
    pub booking_product_event_ticket_id: Option<u64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
