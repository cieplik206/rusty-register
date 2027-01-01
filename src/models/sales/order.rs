//! Port of `packages/Webkul/Sales/src/Models/Order.php`.

use laravel::db;
use laravel::model::{BelongsTo, Faker, FillValue, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, civil::Date};

use super::{Invoice, OrderAddress, OrderItem, OrderPayment, Refund, Shipment};
use crate::models::customer::Customer;
use crate::models::product::Product;
use crate::product::type_instance::type_instance;
use crate::support::translator::trans;

#[model]
pub struct Order {
    pub id: u32,
    pub increment_id: String,
    pub status: Option<String>,
    pub channel_name: Option<String>,
    pub is_guest: Option<bool>,
    pub customer_email: Option<String>,
    pub customer_first_name: Option<String>,
    pub customer_last_name: Option<String>,
    pub shipping_method: Option<String>,
    pub shipping_title: Option<String>,
    pub shipping_description: Option<String>,
    pub coupon_code: Option<String>,
    #[default]
    pub is_gift: bool,
    pub total_item_count: Option<i32>,
    pub total_qty_ordered: Option<i32>,
    pub base_currency_code: Option<String>,
    pub channel_currency_code: Option<String>,
    pub order_currency_code: Option<String>,
    pub grand_total: Option<Decimal>,
    pub base_grand_total: Option<Decimal>,
    pub grand_total_invoiced: Option<Decimal>,
    pub base_grand_total_invoiced: Option<Decimal>,
    pub grand_total_refunded: Option<Decimal>,
    pub base_grand_total_refunded: Option<Decimal>,
    pub sub_total: Option<Decimal>,
    pub base_sub_total: Option<Decimal>,
    pub sub_total_invoiced: Option<Decimal>,
    pub base_sub_total_invoiced: Option<Decimal>,
    pub sub_total_refunded: Option<Decimal>,
    pub base_sub_total_refunded: Option<Decimal>,
    pub discount_percent: Option<Decimal>,
    pub discount_amount: Option<Decimal>,
    pub base_discount_amount: Option<Decimal>,
    pub discount_invoiced: Option<Decimal>,
    pub base_discount_invoiced: Option<Decimal>,
    pub discount_refunded: Option<Decimal>,
    pub base_discount_refunded: Option<Decimal>,
    pub tax_amount: Option<Decimal>,
    pub base_tax_amount: Option<Decimal>,
    pub tax_amount_invoiced: Option<Decimal>,
    pub base_tax_amount_invoiced: Option<Decimal>,
    pub tax_amount_refunded: Option<Decimal>,
    pub base_tax_amount_refunded: Option<Decimal>,
    pub shipping_amount: Option<Decimal>,
    pub base_shipping_amount: Option<Decimal>,
    pub shipping_invoiced: Option<Decimal>,
    pub base_shipping_invoiced: Option<Decimal>,
    pub shipping_refunded: Option<Decimal>,
    pub base_shipping_refunded: Option<Decimal>,
    pub shipping_discount_amount: Option<Decimal>,
    pub base_shipping_discount_amount: Option<Decimal>,
    #[default]
    pub shipping_tax_amount: Decimal,
    #[default]
    pub base_shipping_tax_amount: Decimal,
    #[default]
    pub shipping_tax_refunded: Decimal,
    #[default]
    pub base_shipping_tax_refunded: Decimal,
    #[default]
    pub sub_total_incl_tax: Decimal,
    #[default]
    pub base_sub_total_incl_tax: Decimal,
    #[default]
    pub shipping_amount_incl_tax: Decimal,
    #[default]
    pub base_shipping_amount_incl_tax: Decimal,
    pub customer_id: Option<u32>,
    pub customer_type: Option<String>,
    pub channel_id: Option<u32>,
    pub channel_type: Option<String>,
    pub cart_id: Option<i32>,
    pub applied_cart_rule_ids: Option<String>,
    /// The delivery date promised at checkout, when the shop promised one.
    pub expected_delivery_on: Option<Date>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(filter = OrderItem::parent_id.is_null())]
    pub items: HasMany<OrderItem>,
    #[has_many]
    pub all_items: HasMany<OrderItem>,
    #[has_many]
    pub addresses: HasMany<OrderAddress>,
    #[has_one(filter = OrderAddress::address_type.eq(OrderAddress::ADDRESS_TYPE_BILLING))]
    pub billing_address: HasOne<Option<OrderAddress>>,
    #[has_one(filter = OrderAddress::address_type.eq(OrderAddress::ADDRESS_TYPE_SHIPPING))]
    pub shipping_address: HasOne<Option<OrderAddress>>,
    #[has_one]
    pub payment: HasOne<Option<OrderPayment>>,
    #[has_many]
    pub invoices: HasMany<Invoice>,
    #[has_many]
    pub shipments: HasMany<Shipment>,
    #[has_many]
    pub refunds: HasMany<Refund>,
    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
}

impl Order {
    pub const STATUS_PENDING: &str = "pending";
    pub const STATUS_PENDING_PAYMENT: &str = "pending_payment";
    pub const STATUS_PROCESSING: &str = "processing";
    pub const STATUS_COMPLETED: &str = "completed";
    pub const STATUS_CANCELED: &str = "canceled";
    pub const STATUS_CLOSED: &str = "closed";
    pub const STATUS_FRAUD: &str = "fraud";

    /// `$order->customer_full_name`.
    pub fn customer_full_name(&self) -> String {
        format!(
            "{} {}",
            self.customer_first_name.as_deref().unwrap_or_default(),
            self.customer_last_name.as_deref().unwrap_or_default()
        )
    }

    /// `$order->status_label`: the label of the order's status, in the panel's language. Bagisto
    /// keeps these labels in English.
    pub fn status_label(&self) -> String {
        let status = match self.status.as_deref().unwrap_or_default() {
            Self::STATUS_PENDING_PAYMENT => "pending-payment",
            status @ (Self::STATUS_PENDING
            | Self::STATUS_PROCESSING
            | Self::STATUS_COMPLETED
            | Self::STATUS_CANCELED
            | Self::STATUS_CLOSED
            | Self::STATUS_FRAUD) => status,
            _ => return String::new(),
        };

        trans(&format!("admin::app.sales.orders.view.{status}"), &[])
    }

    /// `$order->total_due`: what is still to be invoiced in the order's currency, less what its
    /// items had canceled.
    pub async fn total_due(&self) -> laravel::Result<Decimal> {
        let due = amount(self.grand_total.as_ref()) - amount(self.grand_total_invoiced.as_ref());

        self.due_after_cancellations(due, |item| &item.price).await
    }

    /// `$order->base_total_due`: what is still to be invoiced in the base currency, less what its
    /// items had canceled.
    pub async fn base_total_due(&self) -> laravel::Result<Decimal> {
        let due = amount(self.base_grand_total.as_ref()) - amount(self.base_grand_total_invoiced.as_ref());

        self.due_after_cancellations(due, |item| &item.base_price).await
    }

    /// `haveStockableItems()`: whether any of its items keeps stock.
    pub async fn have_stockable_items(&self) -> laravel::Result<bool> {
        Ok(self.items().get().await?.iter().any(OrderItem::is_stockable))
    }

    /// `hasOpenInvoice()`: whether one of its invoices is pending, or any invoice is pending
    /// payment (PHP's `orWhere` is not grouped with the relation's `order_id` constraint).
    pub async fn has_open_invoice(&self) -> laravel::Result<bool> {
        Ok(Invoice::query()
            .filter(
                (Invoice::order_id.eq(self.id) & Invoice::state.eq(Invoice::STATUS_PENDING))
                    | Invoice::state.eq(Invoice::STATUS_PENDING_PAYMENT),
            )
            .first()
            .await?
            .is_some())
    }

    /// Whether the order was imported from another system, which settled it: sales operations here
    /// would take stock, move money or write to the customer a second time. An import may still
    /// write inside [`historical`](crate::sales::outbox::historical).
    pub async fn is_read_only(&self) -> laravel::Result<bool> {
        let id = self.id;
        Ok(db::query!(
            "SELECT coalesce(current_setting('rusty_register.historical',true),'off')<>'on' FROM orders
             WHERE id={id} AND origin='historical'"
        )
        .scalar::<bool>()
        .await?
            == Some(true))
    }

    /// `canShip()`.
    pub async fn can_ship(&self) -> laravel::Result<bool> {
        if self.is_closed_or_fraud() || self.is_read_only().await? {
            return Ok(false);
        }

        Ok(self.items().get().await?.iter().any(OrderItem::can_ship))
    }

    /// `canInvoice()`.
    pub async fn can_invoice(&self) -> laravel::Result<bool> {
        if self.is_closed_or_fraud() || self.is_read_only().await? {
            return Ok(false);
        }

        Ok(self.items().get().await?.iter().any(OrderItem::can_invoice))
    }

    /// `canCancel()`.
    pub async fn can_cancel(&self) -> laravel::Result<bool> {
        self.can_cancel_forced(false).await
    }

    /// `canCancel($force)`.
    pub async fn can_cancel_forced(&self, force: bool) -> laravel::Result<bool> {
        if self.is_closed_or_fraud() || self.is_read_only().await? {
            return Ok(false);
        }

        for item in self.items().get().await? {
            if item.can_cancel(force).await? {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// `canRefund()`.
    pub async fn can_refund(&self) -> laravel::Result<bool> {
        if self.is_read_only().await? {
            return Ok(false);
        }

        if !self.is_closed_or_fraud() && self.items().get().await?.iter().any(|item| item.qty_to_refund() > 0) {
            return Ok(true);
        }

        let adjustment_fees: f64 = Refund::query()
            .filter(Refund::order_id.eq(self.id))
            .get()
            .await?
            .iter()
            .map(|refund| amount(refund.base_adjustment_fee.as_ref()))
            .sum();

        Ok(amount(self.base_grand_total_invoiced.as_ref())
            - amount(self.base_grand_total_refunded.as_ref())
            - adjustment_fees
            > 0.0)
    }

    /// `canReorder()`: whether a customer placed it and its products are still for sale.
    pub async fn can_reorder(&self) -> laravel::Result<bool> {
        if self.is_guest.unwrap_or_default() {
            return Ok(false);
        }

        let mut has_reorderable = false;

        for item in self.items().get().await? {
            if item.r#type.as_deref() == Some("booking") {
                continue;
            }

            let product = match item.product_id {
                Some(product_id) => Product::find(product_id).await?,
                None => None,
            };

            let saleable = match product {
                Some(product) => type_instance(&product).is_saleable().await?,
                None => false,
            };

            if !saleable {
                return Ok(false);
            }

            has_reorderable = true;
        }

        Ok(has_reorderable)
    }

    /// `in_array($item->order->status, [STATUS_CLOSED, STATUS_FRAUD])`.
    fn is_closed_or_fraud(&self) -> bool {
        matches!(
            self.status.as_deref(),
            Some(Self::STATUS_CLOSED) | Some(Self::STATUS_FRAUD)
        )
    }

    /// `dueAfterCancellations($due, $priceColumn)`.
    async fn due_after_cancellations(
        &self,
        mut due: f64,
        price: fn(&OrderItem) -> &Decimal,
    ) -> laravel::Result<Decimal> {
        if self.status.as_deref() == Some(Self::STATUS_CANCELED) {
            return Ok(Decimal::from(0));
        }

        for item in self.items().get().await? {
            due -= price(&item).to_f64().unwrap_or_default() * f64::from(item.qty_canceled.unwrap_or(0));
        }

        Ok(Decimal::try_from(due).unwrap_or_default())
    }
}

/// `(float) $order->column`.
fn amount(value: Option<&Decimal>) -> f64 {
    value.and_then(Decimal::to_f64).unwrap_or_default()
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/OrderFactory.php`.
#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Order> {
        let grand_total = Decimal::from(fake.number(0..=9999));

        create!(Order {
            increment_id: NextIncrementId,
            status: Order::STATUS_PENDING,
            channel_name: "Default",
            is_guest: false,
            is_gift: false,
            total_item_count: 1,
            total_qty_ordered: 1,
            base_currency_code: "USD",
            channel_currency_code: "USD",
            order_currency_code: "USD",
            grand_total: grand_total.clone(),
            base_grand_total: grand_total.clone(),
            grand_total_invoiced: grand_total.clone(),
            base_grand_total_invoiced: grand_total.clone(),
            grand_total_refunded: grand_total.clone(),
            sub_total: grand_total.clone(),
            base_sub_total: grand_total.clone(),
            sub_total_invoiced: grand_total.clone(),
            base_sub_total_invoiced: grand_total.clone(),
            sub_total_refunded: grand_total.clone(),
            base_sub_total_refunded: grand_total,
            base_grand_total_refunded: Decimal::from(0),
            customer_type: "Webkul\\Customer\\Models\\Customer",
            channel_id: 1u32,
            channel_type: "Webkul\\Core\\Models\\Channel",
            cart_id: 0,
            shipping_method: "free_free",
            shipping_title: "Free Shipping",
        })
    }

    pub fn pending(self) -> Self {
        self.state(|order, _| order.status(Order::STATUS_PENDING))
    }

    pub fn completed(self) -> Self {
        self.state(|order, _| order.status(Order::STATUS_COMPLETED))
    }

    pub fn closed(self) -> Self {
        self.state(|order, _| order.status(Order::STATUS_CLOSED))
    }
}

/// The factory's `increment_id`: one more than the id of the last order.
struct NextIncrementId;

impl FillValue<String> for NextIncrementId {
    async fn fill(self) -> laravel::Result<String> {
        let last: Option<u32> = Order::query().max(Order::id).await?;

        Ok((last.unwrap_or(0) + 1).to_string())
    }
}
