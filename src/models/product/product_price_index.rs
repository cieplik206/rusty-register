//! Port of `packages/Webkul/Product/src/Models/ProductPriceIndex.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model(table = "product_price_indices")]
pub struct ProductPriceIndex {
    pub id: u32,
    pub product_id: u32,
    pub customer_group_id: Option<u32>,
    #[default]
    pub channel_id: u32,
    #[default]
    pub min_price: Decimal,
    #[default]
    pub regular_min_price: Decimal,
    #[default]
    pub max_price: Decimal,
    #[default]
    pub regular_max_price: Decimal,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
