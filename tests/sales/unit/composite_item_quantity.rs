//! Port of `packages/Webkul/Sales/tests/Unit/CompositeItemQuantityTest.php`.

use app::models::sales::{Order, OrderItem};
use app::sales::order_items;
use app::sales::refunds::{self, NewRefund, NewRefundItems};
use laravel::db::{self, col};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

use crate::support::assert_price;
use crate::support::order::{OrderItemEntry, create_order, create_order_item, invoice_order};
use crate::support::product::{create_configurable_product, set_product_stock};

/// `configurableDocumentOrder($orderedQuantity, $price)`: a configurable order whose variant child
/// carries no quantity of its own, returned with the parent and child items the cart would have
/// built. PHP defaults the price to `100`.
async fn configurable_document_order(
    ordered_quantity: i32,
    price: f64,
) -> laravel::Result<(Order, OrderItem, OrderItem)> {
    let product = create_configurable_product(&[100.0, 200.0]).await?;

    let variant = set_product_stock(&product.variants[0], 50).await?;

    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(product),
            json!({ "qty_ordered": ordered_quantity, "price": price }),
        )],
        None,
    )
    .await?;

    let mut parent_item = order.items[0].clone();

    let mut child_item = create_order_item(
        &order,
        OrderItemEntry::with(
            Some(variant),
            json!({ "parent_id": parent_item.id, "qty_ordered": 0, "price": price }),
        ),
    )
    .await?;

    order.refresh().await?;
    parent_item.refresh().await?;
    child_item.refresh().await?;

    Ok((order, parent_item, child_item))
}

/// `refundItemQuantity($order, $item, $qty)`: refund the given quantity of one of an order's top
/// level items.
async fn refund_item_quantity(order: &Order, item: &OrderItem, qty: i32) -> laravel::Result<()> {
    refunds::create(NewRefund {
        order_id: order.id,
        refund: NewRefundItems {
            items: vec![(item.id, qty)],
            shipping: 0.0,
            adjustment_refund: 0.0,
            adjustment_fee: 0.0,
        },
    })
    .await?;

    Ok(())
}

/// `(int) {Model}::where('order_item_id', $id)->sum('qty')`.
async fn summed_quantity(table: &str, order_item_id: u32) -> laravel::Result<i64> {
    Ok(db::table(table)
        .filter(col("order_item_id").eq(order_item_id))
        .sum::<i64>("qty")
        .await?
        .unwrap_or(0))
}

// Invoicing Part Of A Composite Item

#[laravel::test]
async fn should_invoice_a_configurable_variant_for_the_quantity_invoiced_not_the_whole_order(
    _app: Application,
) -> laravel::Result<()> {
    let (order, parent_item, child_item) = configurable_document_order(3, 100.0).await?;

    invoice_order(&order, vec![(parent_item.id, 1)], None, None).await?;

    assert_eq!(summed_quantity("invoice_items", child_item.id).await?, 1);
    assert_eq!(summed_quantity("invoice_items", parent_item.id).await?, 1);
    Ok(())
}

#[laravel::test]
async fn should_total_a_part_invoiced_configurable_variant_against_the_quantity_invoiced(
    _app: Application,
) -> laravel::Result<()> {
    let (order, parent_item, child_item) = configurable_document_order(3, 100.0).await?;

    invoice_order(&order, vec![(parent_item.id, 1)], None, None).await?;

    let total = db::table("invoice_items")
        .filter(col("order_item_id").eq(child_item.id))
        .sum::<Decimal>("total")
        .await?
        .and_then(|total| total.to_f64())
        .unwrap_or(0.0);

    assert_price(100.0, total, None);
    Ok(())
}

// Refunding Part Of A Composite Item

#[laravel::test]
async fn should_refund_a_configurable_variant_for_the_quantity_refunded_not_the_whole_order(
    _app: Application,
) -> laravel::Result<()> {
    let (mut order, parent_item, child_item) = configurable_document_order(3, 100.0).await?;

    invoice_order(&order, vec![], None, None).await?;

    order.refresh().await?;
    refund_item_quantity(&order, &parent_item, 1).await?;

    assert_eq!(summed_quantity("refund_items", child_item.id).await?, 1);
    assert_eq!(summed_quantity("refund_items", parent_item.id).await?, 1);
    Ok(())
}

#[laravel::test]
async fn should_keep_reserved_what_a_part_refunded_configurable_order_still_owes(
    _app: Application,
) -> laravel::Result<()> {
    let (mut order, parent_item, child_item) = configurable_document_order(3, 100.0).await?;

    order_items::manage_inventory(&parent_item).await?;

    invoice_order(&order, vec![], None, None).await?;

    order.refresh().await?;
    refund_item_quantity(&order, &parent_item, 1).await?;

    let reserved = db::table("product_ordered_inventories")
        .filter(col("product_id").eq(child_item.product_id))
        .sum::<i64>("qty")
        .await?
        .unwrap_or(0);

    assert_eq!(reserved, 2);
    Ok(())
}
