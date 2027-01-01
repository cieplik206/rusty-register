//! Bagisto's `Webkul\Sales` package: what happens to orders after they are placed.

pub mod downloadable_link_purchased;
pub mod exceptions;
pub mod generators;
pub mod invoice_reminders;
pub mod invoices;
pub mod order_creation;
pub mod order_items;
pub mod orders;
pub mod outbox;
pub mod refunds;
pub mod reservations;
pub mod shipments;
pub mod transformers;

use laravel::db::{self, col};

use crate::models::product::{Product, ProductInventory};
use crate::models::sales::{Order, OrderItem};
use crate::product::data::is_empty;

/// `$orderItem->product`.
async fn product_of(item: &OrderItem) -> laravel::Result<Option<Product>> {
    match item.product_id {
        Some(product_id) => Product::find(product_id).await,
        None => Ok(None),
    }
}

/// `$orderItem->parent`.
async fn parent_of(item: &OrderItem) -> laravel::Result<Option<OrderItem>> {
    match item.parent_id {
        Some(parent_id) => OrderItem::find(parent_id).await,
        None => Ok(None),
    }
}

/// `$orderItem->children`.
async fn children_of(item: &OrderItem) -> laravel::Result<Vec<OrderItem>> {
    OrderItem::query()
        .filter(OrderItem::parent_id.eq(item.id))
        .order_by(OrderItem::id)
        .get()
        .await
}

/// `$orderItem->order->channel->id`.
async fn order_channel_id(item: &OrderItem) -> laravel::Result<Option<u32>> {
    match item.order_id {
        Some(order_id) => Ok(Order::find(order_id).await?.and_then(|order| order.channel_id)),
        None => Ok(None),
    }
}

/// `$product->manage_stock`.
async fn manages_stock(product: &Product) -> laravel::Result<bool> {
    Ok(!is_empty(&product.attribute_value("manage_stock").await?))
}

/// `$orderItem->getTypeInstance()->isComposite()`.
fn is_composite(item: &OrderItem) -> bool {
    crate::product::types::is_composite(item.r#type.as_deref().unwrap_or_default())
}

/// `$orderItem->getTypeInstance()->showQuantityBox()`.
fn shows_quantity_box(item: &OrderItem) -> bool {
    crate::product::types::show_quantity_box(item.r#type.as_deref().unwrap_or_default())
}

/// `$channel->inventory_sources()->pluck('id')`, as a subquery.
fn channel_inventory_source_ids(channel_id: u32) -> db::Builder {
    db::table("channel_inventory_sources")
        .select(["inventory_source_id"])
        .filter(col("channel_id").eq(channel_id))
}

/// Take stock locks in the same order for carts and sales, even if their items are reversed.
pub(crate) async fn lock_stock(product_ids: Vec<u32>) -> laravel::Result<()> {
    if !product_ids.is_empty() {
        ProductInventory::query()
            .filter(ProductInventory::product_id.is_in(product_ids))
            .order_by(ProductInventory::id)
            .lock_for_update()
            .pluck(ProductInventory::id)
            .await?;
    }
    Ok(())
}

/// `$product->inventories()` in the inventory sources of the channel, the most stocked first.
async fn channel_inventories(
    product_id: u32,
    channel_id: u32,
    vendor_id: Option<u32>,
) -> laravel::Result<Vec<ProductInventory>> {
    let mut query = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product_id))
        .filter(ProductInventory::inventory_source_id.is_in(channel_inventory_source_ids(channel_id)));

    if let Some(vendor_id) = vendor_id {
        query = query.filter(ProductInventory::vendor_id.eq(vendor_id as i32));
    }

    query
        .order_by(ProductInventory::qty.desc())
        .order_by(ProductInventory::id)
        .get()
        .await
}

/// `$product->inventories()->where('inventory_source_id', $sourceId)->first()`.
async fn source_inventory(product_id: u32, inventory_source_id: u32) -> laravel::Result<Option<ProductInventory>> {
    ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product_id))
        .filter(ProductInventory::inventory_source_id.eq(inventory_source_id))
        .order_by(ProductInventory::id)
        .first()
        .await
}

/// `$a / $b` of two PHP numbers, which throws `DivisionByZeroError` when `$b` is zero.
fn divide(dividend: f64, divisor: f64) -> laravel::Result<f64> {
    if divisor == 0.0 {
        return Err(laravel::Error::msg("Division by zero"));
    }

    Ok(dividend / divisor)
}

/// An integer column written from a PHP number, as MySQL rounds it.
fn whole(value: f64) -> i32 {
    value.round() as i32
}
