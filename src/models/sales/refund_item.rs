//! Port of `packages/Webkul/Sales/src/Models/RefundItem.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct RefundItem {
    pub id: u32,
    pub parent_id: Option<u32>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub sku: Option<String>,
    pub qty: Option<i32>,
    #[default]
    pub price: Decimal,
    #[default]
    pub base_price: Decimal,
    #[default]
    pub total: Decimal,
    #[default]
    pub base_total: Decimal,
    pub tax_amount: Option<Decimal>,
    pub base_tax_amount: Option<Decimal>,
    pub discount_percent: Option<Decimal>,
    pub discount_amount: Option<Decimal>,
    pub base_discount_amount: Option<Decimal>,
    #[default]
    pub price_incl_tax: Decimal,
    #[default]
    pub base_price_incl_tax: Decimal,
    #[default]
    pub total_incl_tax: Decimal,
    #[default]
    pub base_total_incl_tax: Decimal,
    pub product_id: Option<u32>,
    pub product_type: Option<String>,
    pub order_item_id: Option<u32>,
    pub refund_id: Option<u32>,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
