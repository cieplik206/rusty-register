//! Port of `packages/Webkul/Sales/src/Repositories/RefundRepository.php` and
//! `RefundItemRepository.php`.

use laravel::db;
use laravel::model::{create, update};

use super::exceptions::InvalidRefundQuantity;
use super::order_items::{shipment_items_of, shipment_source_id};
use super::{
    channel_inventories, children_of, divide, downloadable_link_purchased, is_composite, manages_stock,
    order_channel_id, order_items, orders, parent_of, product_of, shows_quantity_box, source_inventory, whole,
};
use crate::checkout::{decimal, float, float_or_zero};
use crate::events::{RefundSaved, RefundSaving};
use crate::models::product::ProductOrderedInventory;
use crate::models::sales::{Order, OrderItem, Refund, RefundItem};
use serde_json::{Value, json};

use crate::support::core;
use crate::support::php::php_float;
use crate::support::translator::trans;

/// The `$data` a refund is created from: the order, and what of it to refund
/// (`['order_id' => .., 'refund' => [..]]`).
#[derive(Clone, Debug)]
pub struct NewRefund {
    pub order_id: u32,
    pub refund: NewRefundItems,
}

/// `$data['refund']`.
#[derive(Clone, Debug, Default)]
pub struct NewRefundItems {
    /// Each order item's id and the quantity of it to refund (`[$orderItemId => $qty]`), in the
    /// order given.
    pub items: Vec<(u32, i32)>,
    pub shipping: f64,
    pub adjustment_refund: f64,
    pub adjustment_fee: f64,
}

/// Port of `Webkul\Sales\Repositories\RefundRepository::create`: refunds the given quantities, the
/// shipping and the adjustments of the order, returns the refunded items to stock and moves the
/// order to its state.
pub async fn create(data: NewRefund) -> laravel::Result<Refund> {
    db::transaction(async |_| create_refund(&data).await).await
}

async fn create_refund(data: &NewRefund) -> laravel::Result<Refund> {
    RefundSaving {
        order_id: data.order_id,
    }
    .dispatch()
    .await?;

    let order = Order::find_or_fail(data.order_id).await?;
    let core = core::load().await?;
    let currency = order.order_currency_code.as_deref();

    let total_qty: i32 = data.refund.items.iter().map(|(_, qty)| qty).sum();

    let refund = create!(Refund {
        order_id: order.id,
        total_qty: total_qty,
        state: "refunded",
        base_currency_code: order.base_currency_code.clone(),
        channel_currency_code: order.channel_currency_code.clone(),
        order_currency_code: order.order_currency_code.clone(),
        adjustment_refund: decimal(core.convert_price(data.refund.adjustment_refund, currency).await?),
        base_adjustment_refund: decimal(data.refund.adjustment_refund),
        adjustment_fee: decimal(core.convert_price(data.refund.adjustment_fee, currency).await?),
        base_adjustment_fee: decimal(data.refund.adjustment_fee),
        shipping_amount: decimal(core.convert_price(data.refund.shipping, currency).await?),
        base_shipping_amount: decimal(data.refund.shipping),
    })
    .await?;

    for &(item_id, qty) in &data.refund.items {
        if qty == 0 {
            continue;
        }

        let mut order_item = OrderItem::find_or_fail(item_id).await?;

        let qty = qty.min(order_item.qty_to_refund());
        let qty_ordered = f64::from(order_item.qty_ordered.unwrap_or(0));
        let share = |amount: Option<&laravel::numeric::Decimal>| -> laravel::Result<f64> {
            Ok(divide(float_or_zero(amount), qty_ordered)? * f64::from(qty))
        };

        let tax_amount = share(order_item.tax_amount.as_ref())?;
        let base_tax_amount = share(order_item.base_tax_amount.as_ref())?;
        let price = float(&order_item.price);
        let base_price = float(&order_item.base_price);

        let refund_item = create!(RefundItem {
            refund_id: refund.id,
            order_item_id: order_item.id,
            name: order_item.name.clone(),
            sku: order_item.sku.clone(),
            qty: qty,
            price: order_item.price.clone(),
            price_incl_tax: order_item.price_incl_tax.clone(),
            base_price: order_item.base_price.clone(),
            base_price_incl_tax: order_item.base_price_incl_tax.clone(),
            total: decimal(price * f64::from(qty)),
            total_incl_tax: decimal(price * f64::from(qty) + tax_amount),
            base_total: decimal(base_price * f64::from(qty)),
            base_total_incl_tax: decimal(base_price * f64::from(qty) + base_tax_amount),
            tax_amount: decimal(tax_amount),
            base_tax_amount: decimal(base_tax_amount),
            discount_amount: decimal(share(order_item.discount_amount.as_ref())?),
            base_discount_amount: decimal(share(order_item.base_discount_amount.as_ref())?),
            product_id: order_item.product_id,
            product_type: order_item.product_type.clone(),
            additional: order_item.additional.clone(),
        })
        .await?;

        if is_composite(&order_item) {
            for mut child in children_of(&order_item).await? {
                let final_qty = match child.qty_ordered.filter(|qty| *qty != 0) {
                    Some(child_qty) => divide(f64::from(child_qty), qty_ordered)? * f64::from(qty),
                    None => f64::from(qty),
                };

                create!(RefundItem {
                    refund_id: refund.id,
                    order_item_id: child.id,
                    parent_id: refund_item.id,
                    name: child.name.clone(),
                    sku: child.sku.clone(),
                    qty: whole(final_qty),
                    price: child.price.clone(),
                    base_price: child.base_price.clone(),
                    total: decimal(float(&child.price) * final_qty),
                    base_total: decimal(float(&child.base_price) * final_qty),
                    tax_amount: decimal(0.0),
                    base_tax_amount: decimal(0.0),
                    discount_amount: decimal(0.0),
                    base_discount_amount: decimal(0.0),
                    product_id: child.product_id,
                    product_type: child.product_type.clone(),
                    additional: child.additional.clone(),
                })
                .await?;

                if child.is_stockable() || shows_quantity_box(&child) {
                    return_qty_to_product_inventory(&child, final_qty).await?;
                }

                order_items::collect_totals(&mut child).await?;
            }
        } else if order_item.is_stockable() || shows_quantity_box(&order_item) {
            return_qty_to_product_inventory(&order_item, f64::from(qty)).await?;
        }

        order_items::collect_totals(&mut order_item).await?;

        if order_item.qty_ordered.unwrap_or(0)
            == order_item.qty_refunded.unwrap_or(0) + order_item.qty_canceled.unwrap_or(0)
        {
            downloadable_link_purchased::update_status(&order_item, "expired").await?;
        }
    }

    let refund = collect_totals(refund).await?;

    orders::collect_totals(&order).await?;

    orders::update_order_status(&order, None).await?;

    RefundSaved { refund: refund.clone() }.dispatch().await?;

    Ok(refund)
}

/// Port of `RefundRepository::collectTotals`: the refund's amounts, summed from its items, with
/// the share of the order's shipping tax its shipping refunds.
pub async fn collect_totals(mut refund: Refund) -> laravel::Result<Refund> {
    let (mut sub_total, mut base_sub_total) = (0.0, 0.0);
    let (mut sub_total_incl_tax, mut base_sub_total_incl_tax) = (0.0, 0.0);
    let (mut tax_amount, mut base_tax_amount) = (0.0, 0.0);
    let (mut shipping_tax_amount, mut base_shipping_tax_amount) = (0.0, 0.0);
    let (mut discount_amount, mut base_discount_amount) = (0.0, 0.0);

    for item in RefundItem::query()
        .filter(RefundItem::refund_id.eq(refund.id))
        .filter(RefundItem::parent_id.is_null())
        .order_by(RefundItem::id)
        .get()
        .await?
    {
        tax_amount += float_or_zero(item.tax_amount.as_ref());
        base_tax_amount += float_or_zero(item.base_tax_amount.as_ref());

        discount_amount += float_or_zero(item.discount_amount.as_ref());
        base_discount_amount += float_or_zero(item.base_discount_amount.as_ref());

        sub_total += float(&item.total);
        base_sub_total += float(&item.base_total);

        sub_total_incl_tax += float(&item.total_incl_tax);
        base_sub_total_incl_tax += float(&item.base_total_incl_tax);
    }

    let order = Order::find_or_fail(refund.order_id.unwrap_or_default()).await?;
    let shipping_amount = float_or_zero(refund.shipping_amount.as_ref());
    let base_shipping_amount = float_or_zero(refund.base_shipping_amount.as_ref());

    if float_or_zero(order.shipping_invoiced.as_ref()) != 0.0 {
        shipping_tax_amount = divide(
            float(&order.shipping_tax_amount),
            float_or_zero(order.shipping_invoiced.as_ref()),
        )? * shipping_amount;
        base_shipping_tax_amount = divide(
            float(&order.base_shipping_tax_amount),
            float_or_zero(order.base_shipping_invoiced.as_ref()),
        )? * base_shipping_amount;
    }

    tax_amount += shipping_tax_amount;
    base_tax_amount += base_shipping_tax_amount;

    let grand_total = sub_total + tax_amount + shipping_amount + float_or_zero(refund.adjustment_refund.as_ref())
        - float_or_zero(refund.adjustment_fee.as_ref())
        - discount_amount;
    let base_grand_total =
        base_sub_total + base_tax_amount + base_shipping_amount + float_or_zero(refund.base_adjustment_refund.as_ref())
            - float_or_zero(refund.base_adjustment_fee.as_ref())
            - base_discount_amount;

    update!(refund {
        sub_total: decimal(sub_total),
        base_sub_total: decimal(base_sub_total),
        sub_total_incl_tax: decimal(sub_total_incl_tax),
        base_sub_total_incl_tax: decimal(base_sub_total_incl_tax),
        tax_amount: decimal(tax_amount),
        base_tax_amount: decimal(base_tax_amount),
        shipping_tax_amount: decimal(shipping_tax_amount),
        base_shipping_tax_amount: decimal(base_shipping_tax_amount),
        shipping_amount_incl_tax: decimal(shipping_amount + shipping_tax_amount),
        base_shipping_amount_incl_tax: decimal(base_shipping_amount + base_shipping_tax_amount),
        discount_amount: decimal(discount_amount),
        base_discount_amount: decimal(base_discount_amount),
        grand_total: decimal(grand_total),
        base_grand_total: decimal(base_grand_total),
    })
    .await?;

    Ok(refund)
}

/// Port of `RefundItemRepository::returnQtyToProductInventory`: puts the refunded quantity back
/// into the sources it shipped from, or into the channel's most stocked source for an item that
/// ships nothing, and releases what is left of it from what the order reserved.
async fn return_qty_to_product_inventory(order_item: &OrderItem, quantity: f64) -> laravel::Result<()> {
    let Some(product) = product_of(order_item).await? else {
        return Ok(());
    };

    if !manages_stock(&product).await? {
        return Ok(());
    }

    let mut quantity = quantity;
    let qty_ordered = f64::from(order_item.qty_ordered.unwrap_or(0));
    let qty_shipped = f64::from(order_item.qty_shipped.unwrap_or(0));

    if qty_shipped != 0.0 && quantity > qty_ordered - qty_shipped {
        let non_shipped_qty = qty_ordered - qty_shipped;
        let mut total_shipped_qty_to_refund = quantity - non_shipped_qty;

        if total_shipped_qty_to_refund > 0.0 {
            let parent = parent_of(order_item).await?;

            let shipment_items = match &parent {
                Some(parent) => shipment_items_of(parent).await?,
                None => shipment_items_of(order_item).await?,
            };

            for shipment_item in shipment_items {
                if total_shipped_qty_to_refund == 0.0 {
                    break;
                }

                let Some(source_id) = shipment_source_id(&shipment_item).await?.filter(|id| *id != 0) else {
                    continue;
                };

                let shipped_qty = match &parent {
                    Some(parent) if qty_ordered != 0.0 => {
                        divide(qty_ordered, f64::from(parent.qty_ordered.unwrap_or(0)))?
                            * f64::from(shipment_item.qty.unwrap_or(0))
                    }
                    Some(parent) => f64::from(parent.qty_ordered.unwrap_or(0)),
                    None => f64::from(shipment_item.qty.unwrap_or(0)),
                };

                let shipped_qty_to_refund = total_shipped_qty_to_refund.min(shipped_qty);

                total_shipped_qty_to_refund = if total_shipped_qty_to_refund > shipped_qty {
                    total_shipped_qty_to_refund - shipped_qty
                } else {
                    0.0
                };

                let Some(mut inventory) = source_inventory(product.id, source_id).await? else {
                    return Err(laravel::Error::msg("Call to a member function update() on null"));
                };

                let qty = whole(f64::from(inventory.qty) + shipped_qty_to_refund);
                update!(inventory { qty: qty }).await?;
            }

            // PHP subtracts what is still left to put back, not what was put back.
            quantity -= total_shipped_qty_to_refund;
        }
    } else if !order_item.is_stockable() && shows_quantity_box(order_item) {
        let channel_id = order_channel_id(order_item).await?.unwrap_or_default();

        if let Some(mut inventory) = channel_inventories(product.id, channel_id, None)
            .await?
            .into_iter()
            .next()
        {
            let qty = whole(f64::from(inventory.qty) + quantity);
            update!(inventory { qty: qty }).await?;
        }
    }

    if quantity != 0.0 {
        let channel_id = order_channel_id(order_item).await?.unwrap_or_default();

        let Some(mut ordered_inventory) = ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(product.id))
            .filter(ProductOrderedInventory::channel_id.eq(channel_id))
            .first()
            .await?
        else {
            return Ok(());
        };

        let qty = whole((f64::from(ordered_inventory.qty) - quantity).max(0.0));
        update!(ordered_inventory { qty: qty }).await?;
    }

    Ok(())
}

/// Port of `RefundRepository::getOrderItemsRefundSummary($data, $orderId)`: the subtotal,
/// discount, tax, shipping and grand total of refunding the quantities of `data['items']`, each
/// with its formatted price. Asking for more of an item than is left to refund is an
/// [`InvalidRefundQuantity`].
pub async fn order_items_refund_summary(data: &Value, order_id: u32) -> laravel::Result<Value> {
    let order = Order::find_or_fail(order_id).await?;

    let (mut subtotal, mut discount, mut tax, mut shipping) = (0.0, 0.0, 0.0, 0.0);

    let items: Vec<(String, Value)> = match &data["items"] {
        Value::Object(items) => items.iter().map(|(id, qty)| (id.clone(), qty.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(id, qty)| (id.to_string(), qty.clone()))
            .collect(),
        _ => Vec::new(),
    };

    for (order_item_id, qty) in items {
        let qty = number(&qty);

        if qty == 0.0 {
            continue;
        }

        let order_item = OrderItem::find_or_fail(order_item_id.parse::<u32>().unwrap_or_default()).await?;

        if qty > f64::from(order_item.qty_to_refund()) {
            return Err(InvalidRefundQuantity(trans("admin::app.sales.refunds.create.invalid-qty", &[])).into());
        }

        let qty_ordered = f64::from(order_item.qty_ordered.unwrap_or(0));

        subtotal += float(&order_item.base_price) * qty;
        discount += divide(float_or_zero(order_item.base_discount_amount.as_ref()), qty_ordered)? * qty;
        tax += divide(float_or_zero(order_item.base_tax_amount.as_ref()), qty_ordered)? * qty;
    }

    let shipping_requested = number(&data["shipping"]);
    let base_shipping_invoiced = float_or_zero(order.base_shipping_invoiced.as_ref());

    if base_shipping_invoiced != 0.0 {
        tax += float(&order.base_shipping_tax_amount) / base_shipping_invoiced * shipping_requested;
    }

    shipping += shipping_requested;

    let grand_total =
        subtotal + tax + shipping + number(&data["adjustment_refund"]) - number(&data["adjustment_fee"]) - discount;

    let core = core::current();
    let total =
        |price: f64| json!({ "price": php_float(price), "formatted_price": core.format_base_price(Some(price)) });

    Ok(json!({
        "subtotal": total(subtotal),
        "discount": total(discount),
        "tax": total(tax),
        "shipping": total(shipping),
        "grand_total": total(grand_total),
    }))
}

/// `$value` as PHP's arithmetic reads a request value: numbers and numeric strings as they are,
/// anything else zero.
pub fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => 0.0,
    }
}
