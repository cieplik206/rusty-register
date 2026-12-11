//! Port of `packages/Webkul/Sales/src/Models/Refund.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{Order, RefundItem};

#[model]
pub struct Refund {
    pub id: u32,
    pub increment_id: Option<String>,
    pub state: Option<String>,
    #[default]
    pub email_sent: bool,
    pub total_qty: Option<i32>,
    pub base_currency_code: Option<String>,
    pub channel_currency_code: Option<String>,
    pub order_currency_code: Option<String>,
    pub adjustment_refund: Option<Decimal>,
    pub base_adjustment_refund: Option<Decimal>,
    pub adjustment_fee: Option<Decimal>,
    pub base_adjustment_fee: Option<Decimal>,
    pub sub_total: Option<Decimal>,
    pub base_sub_total: Option<Decimal>,
    pub grand_total: Option<Decimal>,
    pub base_grand_total: Option<Decimal>,
    pub shipping_amount: Option<Decimal>,
    pub base_shipping_amount: Option<Decimal>,
    pub tax_amount: Option<Decimal>,
    pub base_tax_amount: Option<Decimal>,
    pub discount_percent: Option<Decimal>,
    pub discount_amount: Option<Decimal>,
    pub base_discount_amount: Option<Decimal>,
    #[default]
    pub shipping_tax_amount: Decimal,
    #[default]
    pub base_shipping_tax_amount: Decimal,
    #[default]
    pub sub_total_incl_tax: Decimal,
    #[default]
    pub base_sub_total_incl_tax: Decimal,
    #[default]
    pub shipping_amount_incl_tax: Decimal,
    #[default]
    pub base_shipping_amount_incl_tax: Decimal,
    pub order_id: Option<u32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
    #[has_many(filter = RefundItem::parent_id.is_null())]
    pub items: HasMany<RefundItem>,
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/RefundFactory.php`, whose definition is
/// empty: the caller gives the order and the totals.
#[factory(Refund)]
pub struct RefundFactory;

impl RefundFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Refund> {
        create!(Refund {})
    }
}
