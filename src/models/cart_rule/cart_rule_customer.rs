//! Port of `packages/Webkul/CartRule/src/Models/CartRuleCustomer.php`.

use laravel::model::model;

#[model]
pub struct CartRuleCustomer {
    pub id: u32,
    #[default]
    pub times_used: u64,
    pub customer_id: u32,
    pub cart_rule_id: u32,
}
