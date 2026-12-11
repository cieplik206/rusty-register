//! Port of `packages/Webkul/Sales/src/Models/InvoiceItem.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{Invoice, OrderItem};

#[model]
pub struct InvoiceItem {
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
    pub invoice_id: Option<u32>,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub invoice: BelongsTo<Option<Invoice>>,
    #[belongs_to]
    pub order_item: BelongsTo<Option<OrderItem>>,
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/InvoiceItemFactory.php`; the caller gives
/// the invoice and the order item.
///
/// PHP draws the price from `randomFloat(2)` and the quantity from `randomNumber()`, whose product
/// overflows the `decimal(12,4)` totals (the PHP suite never uses this factory); these ranges keep
/// the totals storable.
#[factory(InvoiceItem)]
pub struct InvoiceItemFactory;

impl InvoiceItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<InvoiceItem> {
        let base_price = fake.decimal(0..=99_999, 2);
        let quantity = fake.number(0..=999);
        let total = Decimal::from(quantity) * &base_price;

        create!(InvoiceItem {
            name: fake.word(),
            sku: fake
                .unique()
                .number(1_000_000_000_000i64..=9_999_999_999_999)
                .to_string(),
            qty: quantity,
            price: base_price.clone(),
            base_price,
            total: total.clone(),
            base_total: total,
            tax_amount: Decimal::from(0),
            base_tax_amount: Decimal::from(0),
        })
    }
}
