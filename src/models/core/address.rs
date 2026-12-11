//! Port of `packages/Webkul/Core/src/Models/Address.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Address {
    pub id: u32,
    pub address_type: String,
    pub parent_address_id: Option<u32>,
    pub customer_id: Option<u32>,
    pub cart_id: Option<u32>,
    pub order_id: Option<u32>,
    pub first_name: String,
    pub last_name: String,
    pub gender: Option<String>,
    pub company_name: Option<String>,
    pub address: String,
    pub city: String,
    pub state: Option<String>,
    pub country: Option<String>,
    pub postcode: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub vat_id: Option<String>,
    #[default]
    pub default_address: bool,
    #[default]
    pub use_for_shipping: bool,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
