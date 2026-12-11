//! Port of `packages/Webkul/CatalogRule/src/Models/CatalogRuleProduct.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct CatalogRuleProduct {
    pub id: u32,
    pub starts_from: Option<Timestamp>,
    pub ends_till: Option<Timestamp>,
    #[default]
    pub end_other_rules: bool,
    pub action_type: Option<String>,
    #[default]
    pub discount_amount: Decimal,
    #[default]
    pub sort_order: u32,
    pub product_id: u32,
    pub customer_group_id: u32,
    pub catalog_rule_id: u32,
    pub channel_id: u32,
}
