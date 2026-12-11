//! Port of `packages/Webkul/Admin/tests/Feature/Sales/DocumentScopeTest.php`.

use app::models::sales::{Order, OrderItem};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{invoice_count, refund_count, shipment_count};
use crate::support::order::{OrderItemEntry, create_order, default_inventory_source_id, invoice_order};
use crate::support::{admin_session, form_fields, login_as_admin, route_with};

/// `scopedRefundPayload($items, $shipping)`: the fields the refund form posts alongside the
/// quantities.
fn scoped_refund_payload(items: Value, shipping: f64) -> Vec<(String, String)> {
    form_fields(json!({
        "refund": {
            "items": items,
            "shipping": shipping,
            "adjustment_refund": 0,
            "adjustment_fee": 0,
        },
    }))
}

/// `[$id => $value]`: a PHP array keyed by an id.
fn keyed(id: u32, value: Value) -> Value {
    json!({ id.to_string(): value })
}

// Items Of Another Order

#[laravel::test]
async fn should_refuse_to_invoice_an_item_that_belongs_to_another_order(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;
    let other = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    app.post(route_with("admin.sales.invoices.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({
            "invoice": { "items": keyed(other.items[0].id, json!(1)) },
        })))
        .await;

    assert_eq!(invoice_count(&order).await?, 0);
    assert_eq!(invoice_count(&other).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_ship_an_item_that_belongs_to_another_order(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;
    let other = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    invoice_order(&order, vec![], None, None).await?;

    let source = default_inventory_source_id().await?;

    app.post(route_with("admin.sales.shipments.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({
            "shipment": {
                "source": source,
                "items": keyed(other.items[0].id, keyed(source, json!(1))),
            },
        })))
        .await
        .assert_session_present("error");

    assert_eq!(shipment_count(&order).await?, 0);
    assert_eq!(shipment_count(&other).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_refund_an_item_that_belongs_to_another_order(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;
    let other = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    invoice_order(&order, vec![], None, None).await?;

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(scoped_refund_payload(keyed(other.items[0].id, json!(1)), 0.0))
        .await
        .assert_session_present("error");

    assert_eq!(refund_count(&order).await?, 0);
    assert_eq!(refund_count(&other).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_refund_an_item_of_another_order_that_is_itself_refundable(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;
    let mut other = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    invoice_order(&order, vec![], None, None).await?;
    invoice_order(&other, vec![], None, None).await?;

    other.refresh().await?;
    other.load(Order::items).await?;
    let mut foreign_item: OrderItem = other.items[0].clone();

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(scoped_refund_payload(keyed(foreign_item.id, json!(1)), 0.0))
        .await
        .assert_session_present("error");

    assert_eq!(refund_count(&order).await?, 0);
    assert_eq!(refund_count(&other).await?, 0);

    foreign_item.refresh().await?;
    assert_eq!(foreign_item.qty_refunded.unwrap_or_default() as f64, 0.0);
    Ok(())
}

// Refunded Shipping

#[laravel::test]
async fn should_refuse_to_refund_more_shipping_than_the_order_was_invoiced(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let mut order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    invoice_order(&order, vec![], None, None).await?;

    order.refresh().await?;
    order.load(Order::items).await?;
    let invoiced: f64 = order
        .base_shipping_invoiced
        .clone()
        .map(|amount| amount.to_string().parse().unwrap_or_default())
        .unwrap_or_default();

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(scoped_refund_payload(
            keyed(order.items[0].id, json!(1)),
            invoiced + 1000.0,
        ))
        .await
        .assert_invalid(&["refund.shipping"]);

    assert_eq!(refund_count(&order).await?, 0);
    Ok(())
}
