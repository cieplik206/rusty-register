//! Port of `packages/Webkul/CatalogRule/src/Models/CatalogRuleProductPrice.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::civil;

#[model]
pub struct CatalogRuleProductPrice {
    pub id: u32,
    #[default]
    pub price: Decimal,
    pub rule_date: civil::Date,
    pub starts_from: Option<Timestamp>,
    pub ends_till: Option<Timestamp>,
    pub product_id: u32,
    pub customer_group_id: u32,
    pub catalog_rule_id: u32,
    pub channel_id: u32,
}
