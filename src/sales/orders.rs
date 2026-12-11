//! Port of `packages/Webkul/Sales/src/Repositories/OrderRepository.php`.

use laravel::model::update;

use super::{children_of, downloadable_link_purchased, is_composite, order_items, parent_of};
use crate::checkout::{decimal, float_or_zero};
use crate::events::{OrderCanceled, OrderCanceling, OrderStatusUpdated, OrderStatusUpdating};
use crate::models::sales::{Invoice, Order, OrderItem, Refund};

/// Port of `Webkul\Sales\Repositories\OrderRepository::cancel`: cancels what is left of every item
/// of the order, gives its stock back and moves the order to its state; `false` when the order
/// cannot be canceled.
pub async fn cancel(order: &Order) -> laravel::Result<bool> {
    cancel_forced(order, false).await
}

/// Port of `OrderRepository::cancel($order, $force)`: [`cancel`], letting an admin cancel items
/// the customer may not.
pub async fn cancel_forced(order: &Order, force: bool) -> laravel::Result<bool> {
    if !order.can_cancel_forced(force).await? {
        return Ok(false);
    }

    OrderCanceling { order: order.clone() }.dispatch().await?;

    for item in order.items().get().await? {
        if !item.can_cancel(force).await? {
            continue;
        }

        let order_items = if is_composite(&item) {
            children_of(&item).await?
        } else {
            vec![item.clone()]
        };

        for mut order_item in order_items {
            order_items::return_qty_to_product_inventory(&order_item).await?;

            if order_item.qty_ordered.unwrap_or(0) != 0 {
                let qty_canceled = order_item.qty_canceled.unwrap_or(0) + order_item.qty_to_cancel();
                update!(order_item {
                    qty_canceled: qty_canceled
                })
                .await?;

                if let Some(parent) = parent_of(&order_item).await?
                    && parent.qty_ordered.unwrap_or(0) != 0
                {
                    cancel_what_is_left(parent).await?;
                }
            } else {
                let parent = parent_of(&order_item)
                    .await?
                    .ok_or_else(|| laravel::Error::msg("Attempt to read property \"qty_canceled\" on null"))?;

                cancel_what_is_left(parent).await?;
            }
        }

        downloadable_link_purchased::update_status(&item, "expired").await?;
    }

    update_order_status(order, None).await?;

    OrderCanceled {
        order: Order::find_or_fail(order.id).await?,
    }
    .dispatch()
    .await?;

    Ok(true)
}

/// `$item->qty_canceled += $item->qty_to_cancel; $item->save()`.
async fn cancel_what_is_left(mut item: OrderItem) -> laravel::Result<()> {
    let qty_canceled = item.qty_canceled.unwrap_or(0) + item.qty_to_cancel();

    update!(item {
        qty_canceled: qty_canceled
    })
    .await?;

    Ok(())
}

/// The ordered, invoiced, shipped, refunded and canceled quantities of the order's items.
#[derive(Default)]
struct Quantities {
    ordered: i64,
    invoiced: i64,
    shipped: i64,
    refunded: i64,
    canceled: i64,
}

impl Quantities {
    async fn of(order: &Order) -> laravel::Result<Self> {
        let mut totals = Self::default();

        for item in order.items().get().await? {
            totals.ordered += i64::from(item.qty_ordered.unwrap_or(0));
            totals.invoiced += i64::from(item.qty_invoiced.unwrap_or(0));

            totals.shipped += i64::from(if item.is_stockable() {
                item.qty_shipped.unwrap_or(0)
            } else {
                item.qty_invoiced.unwrap_or(0)
            });

            totals.refunded += i64::from(item.qty_refunded.unwrap_or(0));
            totals.canceled += i64::from(item.qty_canceled.unwrap_or(0));
        }

        Ok(totals)
    }
}

/// Port of `OrderRepository::isInCompletedState`.
pub async fn is_in_completed_state(order: &Order) -> laravel::Result<bool> {
    let qty = Quantities::of(order).await?;

    if qty.ordered == qty.canceled {
        return Ok(false);
    }

    if qty.ordered == qty.refunded + qty.canceled {
        return Ok(false);
    }

    if qty.ordered == qty.invoiced + qty.canceled {
        if qty.invoiced == qty.shipped {
            return Ok(qty.ordered == qty.shipped + qty.canceled);
        }

        return Ok(qty.ordered == qty.shipped + qty.refunded);
    }

    Ok(order.status.as_deref() == Some(Order::STATUS_COMPLETED) && qty.ordered != qty.refunded)
}

/// Port of `OrderRepository::isInCanceledState`.
pub async fn is_in_canceled_state(order: &Order) -> laravel::Result<bool> {
    let qty = Quantities::of(order).await?;

    Ok(qty.ordered == qty.canceled)
}

/// Port of `OrderRepository::isInClosedState`.
pub async fn is_in_closed_state(order: &Order) -> laravel::Result<bool> {
    let qty = Quantities::of(order).await?;

    Ok(qty.ordered == qty.refunded + qty.canceled)
}

/// Port of `Webkul\Sales\Repositories\OrderRepository::updateOrderStatus`: moves the order to
/// `order_state`, or to the state its invoices, shipments and refunds put it in when `None`.
pub async fn update_order_status(order: &Order, order_state: Option<&str>) -> laravel::Result<()> {
    OrderStatusUpdating { order: order.clone() }.dispatch().await?;

    let status = match order_state.filter(|state| !state.is_empty()) {
        Some(state) => state.to_owned(),
        None => {
            let mut status = Order::STATUS_PROCESSING;

            if is_in_completed_state(order).await? {
                status = Order::STATUS_COMPLETED;
            }

            if is_in_canceled_state(order).await? {
                status = Order::STATUS_CANCELED;
            } else if is_in_closed_state(order).await? {
                status = Order::STATUS_CLOSED;
            }

            status.to_owned()
        }
    };

    update!(Order::query().filter(Order::id.eq(order.id)) { status: status }).await?;

    OrderStatusUpdated {
        order: Order::find_or_fail(order.id).await?,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Port of `OrderRepository::collectTotals`: the order's invoiced and refunded amounts, summed
/// from its invoices and refunds.
pub async fn collect_totals(order: &Order) -> laravel::Result<()> {
    let invoices = Invoice::query()
        .filter(Invoice::order_id.eq(order.id))
        .order_by(Invoice::id)
        .get()
        .await?;

    let (mut sub_total, mut base_sub_total) = (0.0, 0.0);
    let (mut shipping, mut base_shipping) = (0.0, 0.0);
    let (mut tax, mut base_tax) = (0.0, 0.0);
    let (mut discount, mut base_discount) = (0.0, 0.0);

    for invoice in &invoices {
        sub_total += float_or_zero(invoice.sub_total.as_ref());
        base_sub_total += float_or_zero(invoice.base_sub_total.as_ref());

        shipping += float_or_zero(invoice.shipping_amount.as_ref());
        base_shipping += float_or_zero(invoice.base_shipping_amount.as_ref());

        tax += float_or_zero(invoice.tax_amount.as_ref());
        base_tax += float_or_zero(invoice.base_tax_amount.as_ref());

        discount += float_or_zero(invoice.discount_amount.as_ref());
        base_discount += float_or_zero(invoice.base_discount_amount.as_ref());
    }

    let refunds = Refund::query()
        .filter(Refund::order_id.eq(order.id))
        .order_by(Refund::id)
        .get()
        .await?;

    let (mut sub_total_refunded, mut base_sub_total_refunded) = (0.0, 0.0);
    let (mut shipping_refunded, mut base_shipping_refunded) = (0.0, 0.0);
    let (mut tax_refunded, mut base_tax_refunded) = (0.0, 0.0);
    let (mut discount_refunded, mut base_discount_refunded) = (0.0, 0.0);
    let (mut grand_total_refunded, mut base_grand_total_refunded) = (0.0, 0.0);

    for refund in &refunds {
        sub_total_refunded += float_or_zero(refund.sub_total.as_ref());
        base_sub_total_refunded += float_or_zero(refund.base_sub_total.as_ref());

        shipping_refunded += float_or_zero(refund.shipping_amount.as_ref());
        base_shipping_refunded += float_or_zero(refund.base_shipping_amount.as_ref());

        tax_refunded += float_or_zero(refund.tax_amount.as_ref());
        base_tax_refunded += float_or_zero(refund.base_tax_amount.as_ref());

        discount_refunded += float_or_zero(refund.discount_amount.as_ref());
        base_discount_refunded += float_or_zero(refund.base_discount_amount.as_ref());

        grand_total_refunded +=
            float_or_zero(refund.adjustment_refund.as_ref()) - float_or_zero(refund.adjustment_fee.as_ref());
        base_grand_total_refunded +=
            float_or_zero(refund.base_adjustment_refund.as_ref()) - float_or_zero(refund.base_adjustment_fee.as_ref());
    }

    grand_total_refunded += sub_total_refunded + shipping_refunded + tax_refunded - discount_refunded;
    base_grand_total_refunded +=
        base_sub_total_refunded + base_shipping_refunded + base_tax_refunded - base_discount_refunded;

    update!(Order::query().filter(Order::id.eq(order.id)) {
        sub_total_invoiced: decimal(sub_total),
        base_sub_total_invoiced: decimal(base_sub_total),
        shipping_invoiced: decimal(shipping),
        base_shipping_invoiced: decimal(base_shipping),
        tax_amount_invoiced: decimal(tax),
        base_tax_amount_invoiced: decimal(base_tax),
        discount_invoiced: decimal(discount),
        base_discount_invoiced: decimal(base_discount),
        grand_total_invoiced: decimal(sub_total + shipping + tax - discount),
        base_grand_total_invoiced: decimal(base_sub_total + base_shipping + base_tax - base_discount),
        sub_total_refunded: decimal(sub_total_refunded),
        base_sub_total_refunded: decimal(base_sub_total_refunded),
        shipping_refunded: decimal(shipping_refunded),
        base_shipping_refunded: decimal(base_shipping_refunded),
        tax_amount_refunded: decimal(tax_refunded),
        base_tax_amount_refunded: decimal(base_tax_refunded),
        discount_refunded: decimal(discount_refunded),
        base_discount_refunded: decimal(base_discount_refunded),
        grand_total_refunded: decimal(grand_total_refunded),
        base_grand_total_refunded: decimal(base_grand_total_refunded),
    })
    .await?;

    Ok(())
}
