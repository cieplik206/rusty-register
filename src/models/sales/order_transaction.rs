//! Port of `packages/Webkul/Sales/src/Models/OrderTransaction.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{Invoice, Order};

#[model]
pub struct OrderTransaction {
    pub id: u32,
    pub transaction_id: String,
    pub status: Option<String>,
    pub r#type: Option<String>,
    pub amount: Option<Decimal>,
    pub payment_method: Option<String>,
    pub data: Option<serde_json::Value>,
    pub invoice_id: u32,
    pub order_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub invoice: BelongsTo<Invoice>,
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/OrderTransactionFactory.php`; the caller
/// gives the order and the invoice.
#[factory(OrderTransaction)]
pub struct OrderTransactionFactory;

impl OrderTransactionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<OrderTransaction> {
        let transaction_id: String = (0..20).map(|_| format!("{:02x}", fake.number(0u8..=255))).collect();

        create!(OrderTransaction {
            transaction_id,
            r#type: "cashondelivery",
            payment_method: "cashondelivery",
            status: "paid",
            ..
        })
    }
}
