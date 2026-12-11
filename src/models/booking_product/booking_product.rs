//! Port of `packages/Webkul/BookingProduct/src/Models/BookingProduct.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct BookingProduct {
    pub id: u32,
    pub product_id: u32,
    pub r#type: String,
    pub qty: Option<i32>,
    pub location: Option<String>,
    #[default]
    pub show_location: bool,
    pub available_every_week: Option<bool>,
    pub available_from: Option<Timestamp>,
    pub available_to: Option<Timestamp>,
    #[default]
    pub allow_cancellation: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
