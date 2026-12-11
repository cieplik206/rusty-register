//! Port of `packages/Webkul/Sales/tests/Unit/OrderTest.php`.

use app::models::sales::Order;
use laravel::testing::prelude::*;

use crate::support::assert_price;
use crate::support::order::{OrderItemEntry, create_guest_order, create_order, invoice_order};
use crate::support::product::{create_simple_product, create_virtual_product, set_product_stock};

/// `$order->refresh()`, the loaded items included.
async fn refresh(order: &mut Order) -> laravel::Result<()> {
    order.refresh().await?;
    order.load(Order::items).await?;
    Ok(())
}

// Available Actions

#[laravel::test]
async fn should_be_invoiceable_shippable_and_cancelable_but_not_refundable_while_untouched(
    _app: Application,
) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    assert!(order.can_invoice().await?);
    assert!(order.can_ship().await?);
    assert!(order.can_cancel().await?);
    assert!(!order.can_refund().await?);
    Ok(())
}

#[laravel::test]
async fn should_be_refundable_and_shippable_but_no_longer_invoiceable_or_cancelable_once_fully_invoiced(
    _app: Application,
) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refresh(&mut order).await?;
    assert!(!order.can_invoice().await?);
    assert!(!order.can_cancel().await?);
    assert!(order.can_ship().await?);
    assert!(order.can_refund().await?);
    Ok(())
}

#[laravel::test]
async fn should_not_be_shippable_when_it_holds_only_non_stockable_items(_app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::of(create_virtual_product(json!({})).await?)],
        None,
    )
    .await?;

    assert!(!order.have_stockable_items().await?);
    assert!(!order.can_ship().await?);
    Ok(())
}

// Reordering

#[laravel::test]
async fn should_not_be_reorderable_when_it_was_placed_by_a_guest(_app: Application) -> laravel::Result<()> {
    let order = create_guest_order(
        json!({}),
        vec![OrderItemEntry::of(create_simple_product(json!({})).await?)],
    )
    .await?;

    assert!(!order.can_reorder().await?);
    Ok(())
}

#[laravel::test]
async fn should_be_reorderable_only_while_its_products_are_still_for_sale(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 5).await?;

    let mut order = create_order(json!({}), vec![OrderItemEntry::of(product.clone())], None).await?;

    assert!(order.can_reorder().await?);

    set_product_stock(&product, 0).await?;

    refresh(&mut order).await?;
    assert!(!order.can_reorder().await?);
    Ok(())
}

// Amounts And Labels

#[laravel::test]
async fn should_report_the_amount_still_due_after_a_partial_invoice(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2, "price": 100 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![(order.items[0].id, 1)], None, None).await?;

    refresh(&mut order).await?;

    assert_price(100.0, order.total_due().await?.to_f64().unwrap_or(0.0), None);
    assert_price(100.0, order.base_total_due().await?.to_f64().unwrap_or(0.0), None);
    Ok(())
}

#[laravel::test]
async fn should_label_its_status_and_name_its_customer(_app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({ "status": Order::STATUS_PENDING_PAYMENT }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;

    assert_eq!(order.status_label(), "Pending Payment");
    assert_eq!(
        order.customer_full_name(),
        format!(
            "{} {}",
            order.customer_first_name.as_deref().unwrap_or_default(),
            order.customer_last_name.as_deref().unwrap_or_default()
        )
    );
    Ok(())
}
