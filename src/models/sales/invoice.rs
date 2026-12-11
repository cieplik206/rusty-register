//! Port of `packages/Webkul/Sales/src/Models/Invoice.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{InvoiceItem, Order};
use crate::support::core;
use crate::support::core::config::display;
use crate::support::translator::trans;

#[model]
pub struct Invoice {
    pub id: u32,
    pub increment_id: Option<String>,
    pub state: Option<String>,
    #[default]
    pub email_sent: bool,
    pub total_qty: Option<i32>,
    pub base_currency_code: Option<String>,
    pub channel_currency_code: Option<String>,
    pub order_currency_code: Option<String>,
    pub sub_total: Option<Decimal>,
    pub base_sub_total: Option<Decimal>,
    pub grand_total: Option<Decimal>,
    pub base_grand_total: Option<Decimal>,
    pub shipping_amount: Option<Decimal>,
    pub base_shipping_amount: Option<Decimal>,
    pub tax_amount: Option<Decimal>,
    pub base_tax_amount: Option<Decimal>,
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
    pub transaction_id: Option<String>,
    #[default]
    pub reminders: i32,
    pub next_reminder_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
    #[has_many(filter = InvoiceItem::parent_id.is_null())]
    pub items: HasMany<InvoiceItem>,
}

impl Invoice {
    pub const STATUS_PENDING: &str = "pending";
    pub const STATUS_PENDING_PAYMENT: &str = "pending_payment";
    pub const STATUS_PAID: &str = "paid";
    pub const STATUS_OVERDUE: &str = "overdue";
    pub const STATUS_REFUNDED: &str = "refunded";

    /// `PaymentTerm::hasPaymentTerm()`: whether the store gives invoices days to be paid in.
    pub fn has_payment_term() -> bool {
        Self::payment_term() != 0
    }

    /// `PaymentTerm::getPaymentTerm()`: `(int) sales.invoice_settings.payment_terms.due_duration`,
    /// in days.
    pub fn payment_term() -> i64 {
        let due_duration = display(&core::current().config_data("sales.invoice_settings.payment_terms.due_duration"));
        let due_duration = due_duration.trim_start();
        let sign_length = usize::from(due_duration.starts_with(['-', '+']));
        let digits = due_duration[sign_length..]
            .find(|character: char| !character.is_ascii_digit())
            .map_or(due_duration.len(), |end| end + sign_length);

        due_duration[..digits].parse().unwrap_or_default()
    }

    /// `PaymentTerm::getFormattedPaymentTerm()`: "15 days", or "1 day" (also for none).
    pub fn formatted_payment_term() -> String {
        let due_duration = Self::payment_term();
        let key = if due_duration > 1 {
            "admin::app.configuration.index.sales.invoice-settings.payment-terms.due-duration-days"
        } else {
            "admin::app.configuration.index.sales.invoice-settings.payment-terms.due-duration-day"
        };

        trans(key, &[("due-duration", &due_duration.to_string())])
    }
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/InvoiceFactory.php`, whose definition is
/// empty: the caller gives the order and the totals.
///
/// The PHP states set a `status` column the `invoices` table doesn't have (an invoice's status is
/// its `state`), so the PHP suite never uses them; these set `state`.
#[factory(Invoice)]
pub struct InvoiceFactory;

impl InvoiceFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Invoice> {
        create!(Invoice {})
    }

    pub fn pending(self) -> Self {
        self.state(|invoice, _| invoice.state(Invoice::STATUS_PENDING))
    }

    pub fn paid(self) -> Self {
        self.state(|invoice, _| invoice.state(Invoice::STATUS_PAID))
    }

    pub fn refunded(self) -> Self {
        self.state(|invoice, _| invoice.state(Invoice::STATUS_REFUNDED))
    }
}
