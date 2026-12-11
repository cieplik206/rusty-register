//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProductEventTicket.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct BookingProductEventTicket {
    pub id: u64,
    pub booking_product_id: u32,
    pub price: Option<Decimal>,
    pub qty: Option<i32>,
    pub special_price: Option<Decimal>,
    pub special_price_from: Option<Timestamp>,
    pub special_price_to: Option<Timestamp>,
}
