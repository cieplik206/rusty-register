//! Port of `packages/Webkul/Sales/src/Repositories/ShipmentRepository.php` and
//! `ShipmentItemRepository.php`.

use laravel::db;
use laravel::model::{create, update};

use super::exceptions::InsufficientInventory;
use super::{children_of, divide, is_composite, manages_stock, order_items, orders, product_of, reservations, whole};
use crate::checkout::{decimal, float, float_or_zero};
use crate::events::{ProductUpdated, ShipmentSaved, ShipmentSaving};
use crate::models::inventory::InventorySource;
use crate::models::product::{Product, ProductInventory};
use crate::models::sales::{Order, OrderAddress, OrderItem, Shipment, ShipmentItem};
use crate::product::types;
use crate::support::{core, translator::trans};

/// The `$data` a shipment is created from: the order, and what ships from where
/// (`['order_id' => .., 'shipment' => [..]]`).
#[derive(Clone, Debug)]
pub struct NewShipment {
    pub order_id: u32,
    pub shipment: NewShipmentItems,
    /// `$data['vendor_id']`, `0` when absent.
    pub vendor_id: Option<u32>,
}

/// `$data['shipment']`.
#[derive(Clone, Debug)]
pub struct NewShipmentItems {
    /// The inventory source the shipment leaves from.
    pub source: u32,
    pub carrier_title: String,
    pub track_number: String,
    /// Each order item's id and the quantity of it to ship from each inventory source
    /// (`[$orderItemId => [$inventorySourceId => $qty]]`), in the order given.
    pub items: Vec<(u32, Vec<(u32, i32)>)>,
}

/// Port of `Webkul\Sales\Repositories\ShipmentRepository::create`: ships the given quantities of
/// the order's items from the source, takes them out of its stock, then moves the order to
/// `order_state` or to the state its invoices and shipments put it in.
pub async fn create(data: NewShipment, order_state: Option<&str>) -> laravel::Result<Shipment> {
    db::transaction(async |_| create_shipment(&data, order_state).await).await
}

async fn create_shipment(data: &NewShipment, order_state: Option<&str>) -> laravel::Result<Shipment> {
    ShipmentSaving {
        order_id: data.order_id,
    }
    .dispatch()
    .await?;

    let order = orders::lock(data.order_id).await?;
    orders::ensure_writable(&order).await?;
    if reservations::blocks_fulfillment(order.id).await?.is_some() {
        return Err(laravel::abort_with(
            409,
            trans("admin::app.sales.shipments.create.reservation-unconfirmed", &[]),
        ));
    }
    let vendor_id = data.vendor_id.unwrap_or(0);

    let shipping_address = OrderAddress::query()
        .filter(OrderAddress::order_id.eq(order.id))
        .filter(OrderAddress::address_type.eq(OrderAddress::ADDRESS_TYPE_SHIPPING))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"id\" on null"))?;

    let mut shipment = create!(Shipment {
        order_id: order.id,
        total_qty: 0,
        total_weight: decimal(0.0),
        carrier_title: data.shipment.carrier_title.clone(),
        track_number: data.shipment.track_number.clone(),
        customer_id: order.customer_id,
        customer_type: order.customer_type.clone(),
        order_address_id: shipping_address.id,
        inventory_source_id: data.shipment.source,
    })
    .await?;

    let (mut total_qty, mut total_weight) = (0, 0.0);

    for (item_id, inventory_sources) in &data.shipment.items {
        let qty = inventory_sources
            .iter()
            .find(|(source_id, _)| *source_id == data.shipment.source)
            .map_or(0, |(_, qty)| *qty);

        let order_item = order.items().filter(OrderItem::id.eq(*item_id)).first_or_fail().await?;

        if qty == 0 {
            continue;
        }
        if qty < 0 || qty > order_item.qty_to_ship() {
            return Err(laravel::abort_with(
                409,
                trans("admin::app.sales.shipments.create.quantity-invalid", &[]),
            ));
        }
        let weight = float_or_zero(order_item.weight.as_ref());

        total_qty += qty;
        total_weight += weight * f64::from(qty);

        create!(ShipmentItem {
            shipment_id: shipment.id,
            order_item_id: order_item.id,
            name: order_item.name.clone(),
            sku: ordered_item_sku(&order_item).await?,
            qty: qty,
            weight: decimal(weight * f64::from(qty)),
            price: order_item.price.clone(),
            price_incl_tax: order_item.price_incl_tax.clone(),
            base_price: order_item.base_price.clone(),
            base_price_incl_tax: order_item.base_price_incl_tax.clone(),
            total: decimal(float(&order_item.price) * f64::from(qty)),
            base_total: decimal(float(&order_item.base_price) * f64::from(qty)),
            product_id: order_item.product_id,
            product_type: order_item.product_type.clone(),
            additional: order_item.additional.clone(),
        })
        .await?;

        if is_composite(&order_item) {
            for child in children_of(&order_item).await? {
                let final_qty = match child.qty_ordered.filter(|qty| *qty != 0) {
                    Some(child_qty) => {
                        divide(f64::from(child_qty), f64::from(order_item.qty_ordered.unwrap_or(0)))? * f64::from(qty)
                    }
                    None => f64::from(qty),
                };

                if let Some(product) = product_of(&child).await? {
                    update_product_inventory(&shipment, &child, product, whole(final_qty), vendor_id).await?;
                }

                let qty_shipped = whole(f64::from(child.qty_shipped.unwrap_or(0)) + final_qty);
                update!(OrderItem::query().filter(OrderItem::id.eq(child.id)) { qty_shipped: qty_shipped }).await?;
            }
        } else if let Some(product) = product_of(&order_item).await? {
            update_product_inventory(&shipment, &order_item, product, qty, vendor_id).await?;
        }

        let qty_shipped = order_item.qty_shipped.unwrap_or(0) + qty;
        update!(OrderItem::query().filter(OrderItem::id.eq(order_item.id)) { qty_shipped: qty_shipped }).await?;
    }

    let inventory_source = InventorySource::find_or_fail(data.shipment.source).await?;

    update!(shipment {
        total_qty: total_qty,
        total_weight: decimal(total_weight),
        inventory_source_name: inventory_source.name,
    })
    .await?;

    let order_state = match order_state {
        Some(state) => Some(state),
        None if order.has_open_invoice().await? => Some(Order::STATUS_PENDING_PAYMENT),
        None => None,
    };

    orders::update_order_status(&order, order_state).await?;

    ShipmentSaved {
        shipment: shipment.clone(),
    }
    .dispatch()
    .await?;

    Ok(shipment)
}

/// `$orderItem->getTypeInstance()->getOrderedItem($orderItem)->sku`: a configurable item ships
/// its variant child's SKU.
async fn ordered_item_sku(order_item: &OrderItem) -> laravel::Result<Option<String>> {
    if !types::has_variants(order_item.r#type.as_deref().unwrap_or_default()) {
        return Ok(order_item.sku.clone());
    }

    let child = OrderItem::query()
        .filter(OrderItem::parent_id.eq(order_item.id))
        .order_by(OrderItem::id)
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"sku\" on null"))?;

    Ok(child.sku)
}

/// Port of `ShipmentItemRepository::updateProductInventory`: takes the shipped quantity out of
/// what the order reserved and out of the source the shipment leaves from.
async fn update_product_inventory(
    shipment: &Shipment,
    item: &OrderItem,
    product: Product,
    qty: i32,
    vendor_id: u32,
) -> laravel::Result<()> {
    if !manages_stock(&product).await? {
        return order_items::release(item, qty).await;
    }

    let inventory = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .filter(ProductInventory::vendor_id.eq(vendor_id as i32))
        .filter(ProductInventory::inventory_source_id.eq(shipment.inventory_source_id.unwrap_or_default()))
        .order_by(ProductInventory::id)
        .lock_for_update()
        .first()
        .await?;
    if inventory.as_ref().is_none_or(|source| source.qty < qty)
        && order_items::has_reservation(item, product.id).await?
        && !core::load()
            .await?
            .config_flag("catalog.inventory.stock_options.back_orders")
    {
        return Err(InsufficientInventory(trans("shop::app.checkout.cart.inventory-warning", &[])).into());
    }

    order_items::release(item, qty).await?;
    let Some(mut inventory) = inventory else {
        return Ok(());
    };

    let left = (inventory.qty - qty).max(0);

    update!(inventory { qty: left }).await?;

    ProductUpdated { product }.dispatch().await?;

    Ok(())
}
