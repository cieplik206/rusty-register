//! Port of `packages/Webkul/CartRule/src/Models/CartRuleCoupon.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil;

use super::CartRule;

#[model]
pub struct CartRuleCoupon {
    pub id: u32,
    pub code: Option<String>,
    #[default]
    pub usage_limit: u32,
    #[default]
    pub usage_per_customer: u32,
    #[default]
    pub times_used: u32,
    #[default]
    pub r#type: u32,
    #[default]
    pub is_primary: bool,
    pub expired_at: Option<civil::Date>,
    pub cart_rule_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub cart_rule: BelongsTo<CartRule>,
}

/// Port of `CartRule/src/Database/Factories/CartRuleCouponFactory.php`. Like the PHP factory, it
/// gives no cart rule: pass one with `for_`, `has` or `cart_rule_id`.
#[factory(CartRuleCoupon)]
pub struct CartRuleCouponFactory;

impl CartRuleCouponFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CartRuleCoupon> {
        create!(CartRuleCoupon {
            code: fake.uuid().to_string(),
            usage_limit: 100u32,
            usage_per_customer: 100u32,
            r#type: 0u32,
            is_primary: true,
            ..
        })
    }
}
