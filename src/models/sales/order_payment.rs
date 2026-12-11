//! Port of `packages/Webkul/Sales/src/Models/OrderPayment.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Order;

#[model(table = "order_payment")]
pub struct OrderPayment {
    pub id: u32,
    pub order_id: Option<u32>,
    pub method: String,
    pub method_title: Option<String>,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/OrderPaymentFactory.php`.
#[factory(OrderPayment)]
pub struct OrderPaymentFactory;

impl OrderPaymentFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<OrderPayment> {
        create!(OrderPayment {
            method: "cashondelivery"
        })
    }
}
