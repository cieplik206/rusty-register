//! Port of `packages/Webkul/Sales/src/Repositories/OrderItemRepository.php`.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::storage;
use serde_json::Value;

use super::exceptions::InsufficientInventory;
use super::{
    channel_inventory_source_ids, children_of, is_composite, manages_stock, order_channel_id, parent_of, product_of,
    source_inventory, whole,
};
use crate::checkout::{decimal, float, float_or_zero};
use crate::models::product::{
    Product, ProductBundleOptionProduct, ProductGroupedProduct, ProductInventory, ProductOrderedInventory,
};
use crate::models::sales::{InvoiceItem, OrderItem, RefundItem, Shipment, ShipmentItem};
use crate::product::type_instance::type_instance;
use crate::support::core;
use crate::support::php;
use crate::support::translator::trans;

/// Port of `OrderItemRepository::collectTotals`: the item's shipped, invoiced and refunded
/// quantities and amounts, summed from its invoice, shipment and refund items.
pub async fn collect_totals(order_item: &mut OrderItem) -> laravel::Result<()> {
    let (mut qty_invoiced, mut qty_shipped, mut qty_refunded) = (0, 0, 0);
    let (mut total_invoiced, mut base_total_invoiced) = (0.0, 0.0);
    let (mut tax_invoiced, mut base_tax_invoiced) = (0.0, 0.0);
    let (mut total_refunded, mut base_total_refunded) = (0.0, 0.0);
    let (mut tax_refunded, mut base_tax_refunded) = (0.0, 0.0);

    for invoice_item in InvoiceItem::query()
        .filter(InvoiceItem::order_item_id.eq(order_item.id))
        .get()
        .await?
    {
        qty_invoiced += invoice_item.qty.unwrap_or(0);

        total_invoiced += float(&invoice_item.total);
        base_total_invoiced += float(&invoice_item.base_total);

        tax_invoiced += float_or_zero(invoice_item.tax_amount.as_ref());
        base_tax_invoiced += float_or_zero(invoice_item.base_tax_amount.as_ref());
    }

    if order_item.parent_id.is_some() {
        // Only the parent has shipment rows. Shipping updates the child directly.
        qty_shipped = order_item.qty_shipped.unwrap_or_default();
    } else {
        for shipment_item in shipment_items_of(order_item).await? {
            qty_shipped += shipment_item.qty.unwrap_or(0);
        }
    }

    for refund_item in RefundItem::query()
        .filter(RefundItem::order_item_id.eq(order_item.id))
        .get()
        .await?
    {
        qty_refunded += refund_item.qty.unwrap_or(0);

        total_refunded += float(&refund_item.total);
        base_total_refunded += float(&refund_item.base_total);

        tax_refunded += float_or_zero(refund_item.tax_amount.as_ref());
        base_tax_refunded += float_or_zero(refund_item.base_tax_amount.as_ref());
    }

    update!(order_item {
        qty_shipped: qty_shipped,
        qty_invoiced: qty_invoiced,
        qty_refunded: qty_refunded,
        total_invoiced: decimal(total_invoiced),
        base_total_invoiced: decimal(base_total_invoiced),
        tax_amount_invoiced: decimal(tax_invoiced),
        base_tax_amount_invoiced: decimal(base_tax_invoiced),
        amount_refunded: decimal(total_refunded),
        base_amount_refunded: decimal(base_total_refunded),
        tax_amount_refunded: decimal(tax_refunded),
        base_tax_amount_refunded: decimal(base_tax_refunded),
    })
    .await?;

    Ok(())
}

/// `$orderItem->shipment_items`.
pub(super) async fn shipment_items_of(order_item: &OrderItem) -> laravel::Result<Vec<ShipmentItem>> {
    ShipmentItem::query()
        .filter(ShipmentItem::order_item_id.eq(order_item.id))
        .order_by(ShipmentItem::id)
        .get()
        .await
}

/// `$shipmentItem->shipment->inventory_source_id`.
pub(super) async fn shipment_source_id(shipment_item: &ShipmentItem) -> laravel::Result<Option<u32>> {
    Ok(Shipment::find(shipment_item.shipment_id)
        .await?
        .and_then(|shipment| shipment.inventory_source_id))
}

/// Port of `Webkul\Sales\Repositories\OrderItemRepository::manageInventory`: reserves the ordered
/// quantity of the item (of each child of a composite item) against its product in the order's
/// channel, failing with [`super::exceptions::InsufficientInventory`] when the stock cannot cover
/// it.
pub async fn manage_inventory(order_item: &OrderItem) -> laravel::Result<()> {
    db::transaction(async |_| reserve(&lock_item(order_item).await?).await).await
}

async fn lock_item(item: &OrderItem) -> laravel::Result<OrderItem> {
    super::orders::lock(item.order_id.unwrap_or_default()).await?;
    OrderItem::find_or_fail(item.id).await
}

pub(super) async fn reserve(item: &OrderItem) -> laravel::Result<()> {
    if is_composite(item) {
        for child in children_of(item).await? {
            reserve_line(&child).await?;
        }
        Ok(())
    } else {
        reserve_line(item).await
    }
}

async fn reserve_line(item: &OrderItem) -> laravel::Result<()> {
    if item.qty_reserved.is_some() {
        return Ok(());
    }
    let Some(product) = product_of(item).await? else {
        return Ok(());
    };
    if crate::inventory::holds::held(&[product.id])
        .await?
        .contains(&product.id)
    {
        return Err(InsufficientInventory(trans("shop::app.checkout.cart.inventory-warning", &[])).into());
    }
    let qty = if manages_stock(&product).await? && crate::product::types::is_inventory_manageable(&product.r#type) {
        reserve_stock(item, &product).await?
    } else {
        0
    };

    update!(OrderItem::query().filter(OrderItem::id.eq(item.id)) { qty_reserved: qty }).await?;
    Ok(())
}

async fn reserve_stock(item: &OrderItem, product: &Product) -> laravel::Result<i32> {
    let product_id = product.id;
    let channel_id = order_channel_id(item).await?.unwrap_or_default();
    if !crate::product::types::is_stockable(&product.r#type)
        && !ProductInventory::query()
            .filter(ProductInventory::product_id.eq(product_id))
            .exists()
            .await?
    {
        return Ok(0);
    }
    let qty = LineQuantities::of(item).await?.open().max(0);
    if qty == 0 {
        return Ok(0);
    }

    let available: i64 = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product_id))
        .filter(
            ProductInventory::inventory_source_id.is_in(
                channel_inventory_source_ids(channel_id).filter(
                    col("inventory_source_id").is_in(
                        db::table("inventory_sources")
                            .select(["id"])
                            .filter(col("status").eq(true)),
                    ),
                ),
            ),
        )
        .lock_for_update()
        .get()
        .await?
        .iter()
        .map(|inventory| i64::from(inventory.qty))
        .sum();

    let reserved = ProductOrderedInventory::query()
        .filter(ProductOrderedInventory::product_id.eq(product_id))
        .filter(ProductOrderedInventory::channel_id.eq(channel_id))
        .lock_for_update()
        .value(ProductOrderedInventory::qty)
        .await?
        .unwrap_or_default();

    if available - i64::from(reserved) < i64::from(qty)
        && !core::load()
            .await?
            .config_flag("catalog.inventory.stock_options.back_orders")
    {
        return Err(InsufficientInventory(trans("shop::app.checkout.cart.inventory-warning", &[])).into());
    }

    // With backorders there may be no source row to lock for the first reservation.
    db::query!(
        "INSERT INTO product_ordered_inventories (product_id, channel_id, qty)
        VALUES ({product_id}, {channel_id}, {qty})
        ON CONFLICT (product_id, channel_id) DO UPDATE
        SET qty = product_ordered_inventories.qty + EXCLUDED.qty"
    )
    .statement()
    .await?;
    Ok(qty)
}

struct LineQuantities {
    ordered: i32,
    canceled: i32,
    invoiced: i32,
    shipped: i32,
    refunded: i32,
    stockable: bool,
}

impl LineQuantities {
    async fn of(item: &OrderItem) -> laravel::Result<Self> {
        let parent = if item.qty_ordered.unwrap_or_default() == 0 {
            parent_of(item).await?
        } else {
            None
        };
        let line = parent.as_ref().unwrap_or(item);
        Ok(Self {
            ordered: line.qty_ordered.unwrap_or_default(),
            canceled: line.qty_canceled.unwrap_or_default(),
            invoiced: line.qty_invoiced.unwrap_or_default(),
            shipped: item
                .qty_shipped
                .unwrap_or_default()
                .max(line.qty_shipped.unwrap_or_default()),
            refunded: line.qty_refunded.unwrap_or_default(),
            stockable: item.is_stockable(),
        })
    }

    // Negative quantities count shipped units already returned to a source.
    fn open(&self) -> i32 {
        self.ordered
            - self.canceled
            - if self.stockable {
                self.shipped + self.refunded
            } else {
                self.invoiced
            }
    }

    fn cancelable(&self) -> i32 {
        (self.ordered - self.canceled - self.invoiced).max(0)
    }
}

/// Decrement the channel total and the line in the same transaction. Old lines have only
/// their document quantities, so infer their remaining reservation on the first release.
pub(super) async fn release(item: &OrderItem, qty: i32) -> laravel::Result<()> {
    let Some(product_id) = item.product_id else {
        return Ok(());
    };
    let open = LineQuantities::of(item).await?.open().max(0);
    if qty <= 0 || open == 0 || item.qty_reserved == Some(0) {
        return Ok(());
    }

    let channel_id = order_channel_id(item).await?.unwrap_or_default();
    let held = match item.qty_reserved {
        Some(held) => held.min(open),
        None => legacy_reservation(product_id, channel_id, open).await?,
    };
    let remaining = (open - qty).max(0).min(held);
    let qty = held - remaining;
    if qty == 0 {
        return Ok(());
    }
    db::query!(
        "UPDATE product_ordered_inventories SET qty = GREATEST(qty - {qty}, 0)
        WHERE product_id = {product_id} AND channel_id = {channel_id}"
    )
    .statement()
    .await?;
    update!(OrderItem::query().filter(OrderItem::id.eq(item.id)) { qty_reserved: remaining }).await?;
    Ok(())
}

/// Gives back everything a line still holds, whatever its documents say.
pub(super) async fn release_all(item: &OrderItem, held: i32) -> laravel::Result<()> {
    let (id, product_id) = (item.id, item.product_id);
    let channel_id = order_channel_id(item).await?.unwrap_or_default();
    db::query!(
        "UPDATE product_ordered_inventories SET qty = GREATEST(qty - {held}, 0)
        WHERE product_id = {product_id} AND channel_id = {channel_id}"
    )
    .statement()
    .await?;
    update!(OrderItem::query().filter(OrderItem::id.eq(id)) { qty_reserved: 0 }).await?;
    Ok(())
}

pub(super) async fn has_reservation(item: &OrderItem, product_id: u32) -> laravel::Result<bool> {
    match item.qty_reserved {
        Some(qty) => Ok(qty > 0),
        None => {
            let channel_id = order_channel_id(item).await?.unwrap_or_default();
            Ok(legacy_reservation(product_id, channel_id, 1).await? > 0)
        }
    }
}

// A legacy line may never have reserved anything. Never attribute a newer line's hold to it.
async fn legacy_reservation(product_id: u32, channel_id: u32, open: i32) -> laravel::Result<i32> {
    let total = ProductOrderedInventory::query()
        .filter(ProductOrderedInventory::product_id.eq(product_id))
        .filter(ProductOrderedInventory::channel_id.eq(channel_id))
        .lock_for_update()
        .value(ProductOrderedInventory::qty)
        .await?
        .unwrap_or_default();
    if total == 0 {
        return Ok(0);
    }
    let tracked = db::query!(
        "SELECT COALESCE(SUM(i.qty_reserved), 0) FROM order_items i
        JOIN orders o ON o.id = i.order_id
        WHERE i.product_id = {product_id} AND i.qty_reserved > 0 AND o.channel_id = {channel_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or_default();
    Ok((i64::from(total) - tracked).clamp(0, i64::from(open)) as i32)
}

pub(crate) async fn cancel(item: &OrderItem, qty: i32) -> laravel::Result<()> {
    let qty = qty.min(item.qty_to_cancel());
    if qty <= 0 {
        return Ok(());
    }
    if is_composite(item) {
        for child in children_of(item).await? {
            let child_qty = child.qty_ordered.unwrap_or_default();
            if child_qty > 0 {
                let units =
                    whole(f64::from(child_qty) * f64::from(qty) / f64::from(item.qty_ordered.unwrap_or_default()));
                cancel_line(&child, units.min(child.qty_to_cancel())).await?;
            } else {
                return_units(&child, qty).await?;
            }
        }
        mark_canceled(item, qty).await
    } else {
        cancel_line(item, qty).await
    }
}

async fn cancel_line(item: &OrderItem, qty: i32) -> laravel::Result<()> {
    if qty > 0 {
        return_units(item, qty).await?;
        mark_canceled(item, qty).await?;
    }
    Ok(())
}

async fn mark_canceled(item: &OrderItem, qty: i32) -> laravel::Result<()> {
    let canceled = item.qty_canceled.unwrap_or_default() + qty;
    update!(OrderItem::query().filter(OrderItem::id.eq(item.id)) { qty_canceled: canceled }).await?;
    Ok(())
}

/// Return the cancelable part of an item, including shipped but uninvoiced units.
pub async fn return_qty_to_product_inventory(order_item: &OrderItem) -> laravel::Result<()> {
    db::transaction(async |_| {
        let item = lock_item(order_item).await?;
        return_units(&item, LineQuantities::of(&item).await?.cancelable()).await
    })
    .await
}

/// Release only the unfulfilled part of the cancelable quantity.
pub async fn update_product_ordered_inventories(order_item: &OrderItem) -> laravel::Result<()> {
    db::transaction(async |_| {
        let item = lock_item(order_item).await?;
        release(&item, LineQuantities::of(&item).await?.cancelable()).await
    })
    .await
}

/// Refunds and cancellations first consume unshipped reservations. Only the excess can
/// restock shipped units, skipping quantities already returned by previous operations.
pub(super) async fn return_units(item: &OrderItem, qty: i32) -> laravel::Result<()> {
    if qty <= 0 {
        return Ok(());
    }
    let line = LineQuantities::of(item).await?;
    if !line.stockable {
        return release(item, qty).await;
    }

    let open = line.open();
    let mut remaining = qty - qty.min(open.max(0));
    if remaining > 0
        && let Some(product) = product_of(item).await?
        && manages_stock(&product).await?
    {
        let parent = parent_of(item).await?;
        let source_item = parent.as_ref().unwrap_or(item);
        let mut skip = (-open).max(0);
        for shipment in shipment_items_of(source_item).await? {
            if remaining == 0 {
                break;
            }
            let shipped = whole(
                super::divide(
                    f64::from(line.ordered),
                    f64::from(source_item.qty_ordered.unwrap_or_default()),
                )? * f64::from(shipment.qty.unwrap_or_default()),
            );
            let returned = skip.min(shipped);
            skip -= returned;
            let units = (shipped - returned).min(remaining);
            if units <= 0 {
                continue;
            }
            let Some(source_id) = shipment_source_id(&shipment).await? else {
                continue;
            };
            let mut inventory = source_inventory(product.id, source_id)
                .await?
                .ok_or_else(|| laravel::Error::msg("Missing shipment inventory source"))?;
            update!(inventory { qty += units }).await?;
            remaining -= units;
        }
    }
    release(item, qty).await
}

/// Port of `Webkul\Sales\Repositories\OrderItemRepository::manageCustomizableOptions`: moves the
/// files the customer uploaded for the item's file options from their cart directory into the
/// order's directory, and points the item's `formatted_customizable_options` at the new paths.
pub async fn manage_customizable_options(order_item: &OrderItem) -> laravel::Result<()> {
    let Some(product) = product_of(order_item).await? else {
        return Ok(());
    };

    let Some(options) = order_item
        .additional
        .as_ref()
        .and_then(|additional| additional.get("formatted_customizable_options"))
        .filter(|options| !crate::product::data::is_empty(options))
        .cloned()
    else {
        return Ok(());
    };

    if !is_customizable(&product).await? {
        return Ok(());
    }

    let mut relocated = Vec::new();

    for mut option in options.as_array().cloned().unwrap_or_default() {
        if option.get("type").and_then(Value::as_str) == Some("file") {
            let old_path = option
                .pointer("/prices/0/label")
                .cloned()
                .unwrap_or_else(|| Value::String(String::new()));

            if let Value::String(old_path) = old_path
                && is_customer_uploaded_file_path(&old_path).await?
            {
                let new_path = format!(
                    "orders/{}/{}",
                    order_item.order_id.unwrap_or_default(),
                    php::basename(&old_path)
                );

                storage::move_to(&old_path, &new_path).await?;

                if let Some(label) = option.pointer_mut("/prices/0/label") {
                    *label = Value::String(new_path);
                }
            }
        }

        relocated.push(option);
    }

    let mut additional = order_item.additional.clone().unwrap_or(Value::Null);
    if let Value::Object(map) = &mut additional {
        map.insert("formatted_customizable_options".into(), Value::Array(relocated));
    }

    let additional = type_instance(&product).additional_options(additional);

    OrderItem::query()
        .filter(OrderItem::id.eq(order_item.id))
        .update()
        .additional(Some(additional))
        .await?;

    Ok(())
}

/// `Simple::isCustomizable` and `Virtual::isCustomizable`: a simple or virtual product that is no
/// child of a configurable, grouped or bundle product.
async fn is_customizable(product: &Product) -> laravel::Result<bool> {
    if !matches!(product.r#type.as_str(), "simple" | "virtual") || product.parent_id.is_some() {
        return Ok(false);
    }

    if ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::associated_product_id.eq(product.id))
        .exists()
        .await?
    {
        return Ok(false);
    }

    Ok(!ProductBundleOptionProduct::query()
        .filter(ProductBundleOptionProduct::product_id.eq(product.id))
        .exists()
        .await?)
}

/// `OrderItemRepository::isCustomerUploadedFilePath`: only a file the customer uploaded into
/// `carts/` is relocated, as the label comes from the request.
async fn is_customer_uploaded_file_path(path: &str) -> laravel::Result<bool> {
    if path.is_empty() {
        return Ok(false);
    }

    if path == ".." || path.starts_with("../") || path.ends_with("/..") || path.contains("/../") {
        return Ok(false);
    }

    if !path.starts_with("carts/") {
        return Ok(false);
    }

    storage::exists(path).await
}
