//! Port of `packages/Webkul/Sales/src/Models/ShipmentItem.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct ShipmentItem {
    pub id: u32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub sku: Option<String>,
    pub qty: Option<i32>,
    pub weight: Option<Decimal>,
    pub price: Option<Decimal>,
    pub base_price: Option<Decimal>,
    pub total: Option<Decimal>,
    pub base_total: Option<Decimal>,
    #[default]
    pub price_incl_tax: Decimal,
    #[default]
    pub base_price_incl_tax: Decimal,
    pub product_id: Option<u32>,
    pub product_type: Option<String>,
    pub order_item_id: Option<u32>,
    pub shipment_id: u32,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
