//! Port of `packages/Webkul/Sales/src/Repositories/OrderItemRepository.php`.

use laravel::db::{self, col};
use laravel::model::{create, update};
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

    for shipment_item in shipment_items_of(order_item).await? {
        qty_shipped += shipment_item.qty.unwrap_or(0);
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
    let mut order_items = Vec::new();

    if is_composite(order_item) {
        for child in children_of(order_item).await? {
            if let Some(product) = product_of(&child).await?
                && manages_stock(&product).await?
            {
                order_items.push((child, product));
            }
        }
    } else if let Some(product) = product_of(order_item).await?
        && manages_stock(&product).await?
    {
        order_items.push((order_item.clone(), product));
    }

    for (item, product) in order_items {
        if !ProductInventory::query()
            .filter(ProductInventory::product_id.eq(product.id))
            .exists()
            .await?
        {
            continue;
        }

        let channel_id = order_channel_id(order_item).await?.unwrap_or_default();

        let available: i64 = ProductInventory::query()
            .filter(ProductInventory::product_id.eq(product.id))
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

        let ordered_inventory = ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(product.id))
            .filter(ProductOrderedInventory::channel_id.eq(channel_id))
            .lock_for_update()
            .first()
            .await?;

        let qty = match item.qty_ordered.filter(|qty| *qty != 0) {
            Some(qty) => qty,
            None => parent_of(&item)
                .await?
                .and_then(|parent| parent.qty_ordered)
                .unwrap_or(1),
        };

        let reserved = ordered_inventory.as_ref().map_or(0, |ordered| i64::from(ordered.qty));

        if available - reserved < i64::from(qty)
            && !core::load()
                .await?
                .config_flag("catalog.inventory.stock_options.back_orders")
        {
            return Err(InsufficientInventory(trans("shop::app.checkout.cart.inventory-warning", &[])).into());
        }

        match ordered_inventory {
            Some(mut ordered_inventory) => {
                update!(ordered_inventory { qty += qty }).await?;
            }
            None => {
                create!(ProductOrderedInventory {
                    qty: qty,
                    product_id: item.product_id.unwrap_or(product.id),
                    channel_id: channel_id,
                })
                .await?;
            }
        }
    }

    Ok(())
}

/// Port of `OrderItemRepository::returnQtyToProductInventory`: releases what the item reserved,
/// and puts its shipped quantity back into the sources it shipped from when its product manages
/// stock.
pub async fn return_qty_to_product_inventory(order_item: &OrderItem) -> laravel::Result<()> {
    let Some(product) = product_of(order_item).await? else {
        return Ok(());
    };

    update_product_ordered_inventories(order_item).await?;

    if !manages_stock(&product).await? || !order_item.is_stockable() {
        return Ok(());
    }

    let parent = parent_of(order_item).await?;

    let shipment_items = match &parent {
        Some(parent) => shipment_items_of(parent).await?,
        None => shipment_items_of(order_item).await?,
    };

    for shipment_item in shipment_items {
        let mut shipped_qty = match &parent {
            Some(parent) => match order_item.qty_ordered.filter(|qty| *qty != 0) {
                Some(qty_ordered) => {
                    super::divide(f64::from(qty_ordered), f64::from(parent.qty_ordered.unwrap_or(0)))?
                        * f64::from(shipment_item.qty.unwrap_or(0))
                }
                None => f64::from(parent.qty_ordered.unwrap_or(0)),
            },
            None => f64::from(shipment_item.qty.unwrap_or(0)),
        };

        shipped_qty -= f64::from(order_item.qty_invoiced.unwrap_or(0));

        let Some(source_id) = shipment_source_id(&shipment_item).await? else {
            continue;
        };

        let Some(mut inventory) = source_inventory(product.id, source_id).await? else {
            return Err(laravel::Error::msg("Call to a member function update() on null"));
        };

        let qty = whole(f64::from(inventory.qty) + shipped_qty);

        update!(inventory { qty: qty }).await?;
    }

    Ok(())
}

/// Port of `Webkul\Sales\Repositories\OrderItemRepository::updateProductOrderedInventories`:
/// releases what the item still holds reserved against its product once it is canceled, refunded
/// or shipped.
pub async fn update_product_ordered_inventories(order_item: &OrderItem) -> laravel::Result<()> {
    let Some(product_id) = order_item.product_id else {
        return Ok(());
    };

    let channel_id = order_channel_id(order_item).await?.unwrap_or_default();

    let Some(mut ordered_inventory) = ProductOrderedInventory::query()
        .filter(ProductOrderedInventory::product_id.eq(product_id))
        .filter(ProductOrderedInventory::channel_id.eq(channel_id))
        .first()
        .await?
    else {
        return Ok(());
    };

    let parent = parent_of(order_item).await?;

    let qty_shipped = match order_item.qty_shipped.filter(|qty| *qty != 0) {
        Some(qty) => qty,
        None => parent.as_ref().and_then(|parent| parent.qty_shipped).unwrap_or(0),
    };

    let qty_ordered = match order_item.qty_ordered.filter(|qty| *qty != 0) {
        Some(qty) => qty,
        None => parent.as_ref().and_then(|parent| parent.qty_ordered).unwrap_or(0),
    };

    let qty = (ordered_inventory.qty + qty_shipped - qty_ordered).max(0);

    update!(ordered_inventory { qty: qty }).await?;

    Ok(())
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
