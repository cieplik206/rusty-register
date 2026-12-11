//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProductEventTicketTranslation.php`.

use laravel::model::model;

#[model]
pub struct BookingProductEventTicketTranslation {
    pub id: u64,
    pub booking_product_event_ticket_id: u64,
    pub locale: String,
    pub name: Option<String>,
    pub description: Option<String>,
}
