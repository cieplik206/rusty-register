//! Port of `packages/Webkul/Omnibus/src/Models/OmnibusPrice.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model(table = "product_omnibus_prices")]
pub struct OmnibusPrice {
    pub id: u64,
    pub product_id: u32,
    pub channel_id: u32,
    pub currency_code: String,
    pub price: Decimal,
    pub recorded_at: Timestamp,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
