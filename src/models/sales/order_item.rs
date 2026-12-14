//! Port of `packages/Webkul/Sales/src/Models/OrderItem.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use serde_json::json;

use super::Order;
use crate::models::booking_product::Booking;
use crate::models::product::Product;

#[model]
pub struct OrderItem {
    pub id: u32,
    pub sku: Option<String>,
    pub r#type: Option<String>,
    pub name: Option<String>,
    pub coupon_code: Option<String>,
    pub weight: Option<Decimal>,
    pub total_weight: Option<Decimal>,
    pub qty_ordered: Option<i32>,
    /// None for lines created before reservation tracking or not yet processed.
    pub qty_reserved: Option<i32>,
    pub qty_shipped: Option<i32>,
    pub qty_invoiced: Option<i32>,
    pub qty_canceled: Option<i32>,
    pub qty_refunded: Option<i32>,
    #[default]
    pub price: Decimal,
    #[default]
    pub base_price: Decimal,
    #[default]
    pub total: Decimal,
    #[default]
    pub base_total: Decimal,
    #[default]
    pub total_invoiced: Decimal,
    #[default]
    pub base_total_invoiced: Decimal,
    #[default]
    pub amount_refunded: Decimal,
    #[default]
    pub base_amount_refunded: Decimal,
    pub discount_percent: Option<Decimal>,
    pub discount_amount: Option<Decimal>,
    pub base_discount_amount: Option<Decimal>,
    pub discount_invoiced: Option<Decimal>,
    pub base_discount_invoiced: Option<Decimal>,
    pub discount_refunded: Option<Decimal>,
    pub base_discount_refunded: Option<Decimal>,
    pub tax_percent: Option<Decimal>,
    pub tax_amount: Option<Decimal>,
    pub base_tax_amount: Option<Decimal>,
    pub tax_amount_invoiced: Option<Decimal>,
    pub base_tax_amount_invoiced: Option<Decimal>,
    pub tax_amount_refunded: Option<Decimal>,
    pub base_tax_amount_refunded: Option<Decimal>,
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
    pub order_id: Option<u32>,
    pub tax_category_id: Option<u32>,
    pub parent_id: Option<u32>,
    pub additional: Option<serde_json::Value>,
    pub rma_return_period: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
    #[belongs_to]
    pub product: BelongsTo<Option<Product>>,
    #[has_many(foreign_key = "parent_id")]
    pub children: HasMany<OrderItem>,
}

impl OrderItem {
    /// `$item->qty_to_invoice`: what is ordered and neither invoiced nor canceled.
    pub fn qty_to_invoice(&self) -> i32 {
        self.qty_ordered.unwrap_or(0) - self.qty_invoiced.unwrap_or(0) - self.qty_canceled.unwrap_or(0)
    }

    /// `$item->qty_to_ship`: what is ordered and neither shipped, refunded nor canceled, for an
    /// item of a stockable product type.
    pub fn qty_to_ship(&self) -> i32 {
        if !self.is_stockable() {
            return 0;
        }

        self.qty_ordered.unwrap_or(0)
            - self.qty_shipped.unwrap_or(0)
            - self.qty_refunded.unwrap_or(0)
            - self.qty_canceled.unwrap_or(0)
    }

    /// `$item->isStockable()`: whether the item's product type keeps stock.
    pub fn is_stockable(&self) -> bool {
        crate::product::types::is_stockable(self.r#type.as_deref().unwrap_or_default())
    }
}

impl OrderItem {
    /// `$item->canShip()`.
    pub fn can_ship(&self) -> bool {
        self.is_stockable() && self.qty_to_ship() > 0
    }

    /// `$item->canInvoice()`.
    pub fn can_invoice(&self) -> bool {
        self.qty_to_invoice() > 0
    }

    /// `$item->qty_to_cancel`: what is ordered and neither canceled nor invoiced.
    pub fn qty_to_cancel(&self) -> i32 {
        self.qty_ordered.unwrap_or(0) - self.qty_canceled.unwrap_or(0) - self.qty_invoiced.unwrap_or(0)
    }

    /// `$item->qty_to_refund`: what is invoiced and not yet refunded.
    pub fn qty_to_refund(&self) -> i32 {
        self.qty_invoiced.unwrap_or(0) - self.qty_refunded.unwrap_or(0)
    }

    /// `$item->canCancel($force)`: something is left to cancel, and the customer may cancel it
    /// unless forced.
    pub async fn can_cancel(&self, force: bool) -> laravel::Result<bool> {
        if self.qty_to_cancel() <= 0 {
            return Ok(false);
        }

        Ok(force || self.is_cancelable_by_customer().await?)
    }

    /// `$item->isCancelableByCustomer()`: a booking whose snapshot disallows cancellation is not.
    pub async fn is_cancelable_by_customer(&self) -> laravel::Result<bool> {
        let booking = Booking::query()
            .filter(Booking::order_item_id.eq(self.id))
            .first()
            .await?;

        Ok(!booking.is_some_and(|booking| !booking.allow_cancellation))
    }
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/OrderItemFactory.php`; the caller gives
/// the order and the product.
#[factory(OrderItem)]
pub struct OrderItemFactory;

impl OrderItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<OrderItem> {
        let price = fake.decimal(0..=1000, 4);

        create!(OrderItem {
            price: price.clone(),
            base_price: price.clone(),
            total: price.clone(),
            base_total: price,
            qty_ordered: 1,
            qty_shipped: 0,
            qty_invoiced: 0,
            qty_canceled: 0,
            qty_refunded: 0,
            additional: json!([]),
            created_at: laravel::now(),
            updated_at: laravel::now(),
            product_type: "Webkul\\Product\\Models\\Product",
        })
    }
}
