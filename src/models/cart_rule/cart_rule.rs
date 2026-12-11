//! Port of `packages/Webkul/CartRule/src/Models/CartRule.php`.

use laravel::model::{BelongsToMany, Faker, HasOne, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::CartRuleCoupon;
use crate::models::core::Channel;
use crate::models::customer::CustomerGroup;

#[model]
pub struct CartRule {
    pub id: u32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub starts_from: Option<Timestamp>,
    pub ends_till: Option<Timestamp>,
    #[default]
    pub status: bool,
    #[default]
    pub coupon_type: i32,
    #[default]
    pub use_auto_generation: bool,
    #[default]
    pub usage_per_customer: i32,
    #[default]
    pub uses_per_coupon: i32,
    #[default]
    pub times_used: u32,
    #[default]
    pub condition_type: i8,
    pub conditions: Option<serde_json::Value>,
    #[default]
    pub end_other_rules: bool,
    #[default]
    pub uses_attribute_conditions: bool,
    pub action_type: Option<String>,
    #[default]
    pub discount_amount: Decimal,
    #[default]
    pub discount_quantity: i32,
    #[default]
    pub discount_step: String,
    #[default]
    pub apply_to_shipping: bool,
    #[default]
    pub free_shipping: bool,
    #[default]
    pub sort_order: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(table = "cart_rule_channels")]
    pub cart_rule_channels: BelongsToMany<Channel>,
    #[belongs_to_many(table = "cart_rule_customer_groups")]
    pub cart_rule_customer_groups: BelongsToMany<CustomerGroup>,
    #[has_one]
    pub cart_rule_coupon: HasOne<Option<CartRuleCoupon>>,
}

/// Port of `CartRule/src/Database/Factories/CartRuleFactory.php`.
#[factory(CartRule)]
pub struct CartRuleFactory;

impl CartRuleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CartRule> {
        create!(CartRule {
            name: fake.words(3),
            description: fake.sentence(),
            starts_from: None::<Timestamp>,
            ends_till: None::<Timestamp>,
            coupon_type: 0,
            use_auto_generation: false,
            usage_per_customer: 100,
            uses_per_coupon: 100,
            times_used: 0u32,
            condition_type: 2i8,
            action_type: "by_percent",
            discount_amount: fake.decimal(1..=50, 0),
            end_other_rules: false,
            uses_attribute_conditions: false,
            discount_quantity: 0,
            discount_step: "0",
            apply_to_shipping: false,
            free_shipping: false,
            sort_order: 0u32,
            status: true,
            conditions: None::<serde_json::Value>,
        })
    }
}
