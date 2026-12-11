//! Port of `packages/Webkul/CartRule/src/Models/CartRuleCouponUsage.php`.

use laravel::model::model;

#[model(table = "cart_rule_coupon_usage")]
pub struct CartRuleCouponUsage {
    pub id: u32,
    #[default]
    pub times_used: i32,
    pub cart_rule_coupon_id: u32,
    pub customer_id: u32,
}
