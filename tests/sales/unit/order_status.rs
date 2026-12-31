//! Port of `packages/Webkul/Sales/tests/Unit/OrderStatusTest.php`.

use app::models::sales::{Invoice, Order};
use app::sales::refunds::{self, NewRefund, NewRefundItems};
use app::sales::{generators, orders};
use laravel::db;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

use crate::support::order::{OrderItemEntry, create_order, invoice_order, ship_order};
use crate::support::product::{create_simple_product, create_virtual_product, set_product_stock};
use crate::support::{assert_price, set_config};

/// `refundOrder($order, $qty)`: refund the given quantity of every item of an order through the
/// refund pipeline.
async fn refund_order(order: &Order, qty: i32) -> laravel::Result<()> {
    refunds::create(NewRefund {
        order_id: order.id,
        refund: NewRefundItems {
            items: order.items.iter().map(|item| (item.id, qty)).collect(),
            shipping: 0.0,
            adjustment_refund: 0.0,
            adjustment_fee: 0.0,
        },
    })
    .await?;

    Ok(())
}

/// `$order->refresh()`, the loaded items included.
async fn refresh(order: &mut Order) -> laravel::Result<()> {
    order.refresh().await?;
    order.load(Order::items).await?;
    Ok(())
}

/// `(float) $order->{amount}`.
fn amount(value: &Option<Decimal>) -> f64 {
    value.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0)
}

// Status Lifecycle

#[laravel::test]
async fn should_start_out_pending(_app: Application) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PENDING));
    Ok(())
}

#[laravel::test]
async fn should_move_to_processing_once_part_of_it_is_invoiced(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![(order.items[0].id, 1)], None, None).await?;

    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    Ok(())
}

#[laravel::test]
async fn should_keep_processing_while_shipped_items_await_their_invoice(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 10).await?;
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    ship_order(&order, vec![], None).await?;

    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    Ok(())
}

#[laravel::test]
async fn should_complete_once_every_item_is_invoiced_and_shipped(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 10).await?;
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    ship_order(&order, vec![], None).await?;

    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_COMPLETED));
    Ok(())
}

#[laravel::test]
async fn should_complete_an_order_of_non_stockable_items_as_soon_as_it_is_invoiced(
    _app: Application,
) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_virtual_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_COMPLETED));
    Ok(())
}

#[laravel::test]
async fn should_take_the_status_a_caller_forces_on_it(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    orders::update_order_status(&order, Some(Order::STATUS_FRAUD)).await?;

    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_FRAUD));
    Ok(())
}

// Cancellation

#[laravel::test]
async fn should_be_canceled_once_every_item_is_canceled(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    assert!(orders::cancel(&order).await?);
    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_CANCELED));
    assert_eq!(order.items[0].qty_canceled, Some(2));
    Ok(())
}

#[laravel::test]
async fn should_not_be_canceled_once_it_has_been_invoiced(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::of(create_simple_product(json!({})).await?)],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refresh(&mut order).await?;
    assert!(!orders::cancel(&order).await?);
    refresh(&mut order).await?;
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    Ok(())
}

// Refunds

#[laravel::test]
async fn should_close_once_everything_invoiced_has_been_refunded(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2, "price": 50 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refresh(&mut order).await?;
    refund_order(&order, 2).await?;

    refresh(&mut order).await?;

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_CLOSED));
    assert_price(100.0, amount(&order.grand_total_refunded), None);
    Ok(())
}

#[laravel::test]
async fn should_stay_processing_after_a_partial_refund(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2, "price": 50 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refresh(&mut order).await?;
    refund_order(&order, 1).await?;

    refresh(&mut order).await?;

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_price(50.0, amount(&order.grand_total_refunded), None);
    Ok(())
}

// Totals And Numbering

#[laravel::test]
async fn should_hold_the_invoice_totals_against_the_order(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2, "price": 100 }),
        )],
        None,
    )
    .await?;

    invoice_order(
        &order,
        vec![(order.items[0].id, 1)],
        Some(Invoice::STATUS_PENDING),
        None,
    )
    .await?;

    refresh(&mut order).await?;

    assert_price(100.0, amount(&order.grand_total_invoiced), None);
    assert_price(100.0, order.total_due().await?.to_f64().unwrap_or(0.0), None);
    assert!(order.has_open_invoice().await?);
    Ok(())
}

#[laravel::test]
async fn should_number_a_new_order_from_the_configured_prefix_length_and_suffix(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.order_settings.order_number.order_number_prefix", json!("ORD-")),
        ("sales.order_settings.order_number.order_number_length", json!("6")),
        ("sales.order_settings.order_number.order_number_suffix", json!("-EU")),
    ])
    .await?;

    let next = db::table("orders").max::<u32>("id").await?.unwrap_or(0) + 1;

    assert_eq!(generators::order_sequencer().await?, format!("ORD-{next:06}-EU"));
    Ok(())
}

#[laravel::test]
async fn should_number_orders_from_the_configured_start_and_skip_taken_numbers(
    _app: Application,
) -> laravel::Result<()> {
    // A sequence keeps its position when a test rolls back, so start past wherever it is now.
    let start = db::query!("SELECT last_value FROM rr_order_numbers")
        .scalar::<i64>()
        .await?
        .unwrap_or_default()
        + 100;
    set_config(&[(
        "sales.order_settings.order_number.order_number_start",
        json!(start.to_string()),
    )])
    .await?;

    assert_eq!(generators::order_sequencer().await?, start.to_string());

    let taken = (start + 1).to_string();
    db::query!("INSERT INTO orders(increment_id,origin,status) VALUES({taken},'historical','completed')")
        .insert()
        .await?;

    assert_eq!(generators::order_sequencer().await?, (start + 2).to_string());
    Ok(())
}
