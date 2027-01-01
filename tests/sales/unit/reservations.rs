use app::events::OrderStatusUpdating;
use app::models::product::{Product, ProductInventory, ProductInventoryIndex, ProductOrderedInventory};
use app::models::sales::{Order, OrderItem};
use app::sales::exceptions::InsufficientInventory;
use app::sales::refunds::{self, NewRefund, NewRefundItems};
use app::sales::{order_creation, order_items, orders};
use laravel::{db, event::Event, mail, model::create, testing::prelude::*};

use crate::support::order::{OrderItemEntry, create_order, invoice_order, ship_order};
use crate::support::product::{create_simple_product, create_virtual_product, default_channel, set_product_stock};
use crate::support::set_config;

async fn buy(product: &Product, qty: i32) -> laravel::Result<Order> {
    order_creation::create(&json!({
        "channel_id": default_channel().await?.id, "payment": {"method": "cash"},
        "billing_address": {}, "shipping_address": {"address_type": "cart_shipping"},
        "items": [{"product_id": product.id, "type": product.r#type, "qty_ordered": qty, "sku": product.sku}]
    }))
    .await
}

async fn quantities(product: &Product) -> laravel::Result<(i32, i32)> {
    let stock = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .value(ProductInventory::qty)
        .await?
        .unwrap_or_default();
    let reserved = ProductOrderedInventory::query()
        .filter(ProductOrderedInventory::product_id.eq(product.id))
        .value(ProductOrderedInventory::qty)
        .await?
        .unwrap_or_default();
    Ok((stock, reserved))
}

fn failing_status_update() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<OrderStatusUpdating>| {
                Err(laravel::Error::msg("injected status failure"))
            });
        })
        .create()
}

#[laravel::test(app = failing_status_update)]
async fn failed_cancellation_rolls_back_items_and_reservation(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = create_simple_product(json!({})).await?;
    let order = buy(&product, 2).await?;
    let before = quantities(&product).await?;
    let error = orders::cancel(&order).await.unwrap_err();
    assert!(error.to_string().contains("injected status failure"), "{error}");
    assert_eq!(Order::find_or_fail(order.id).await?.status, order.status);
    let item = order.items().first_or_fail().await?;
    assert_eq!((item.qty_canceled.unwrap_or_default(), item.qty_reserved), (0, Some(2)));
    assert_eq!(quantities(&product).await?, before);
    Ok(())
}

#[laravel::test]
async fn missing_inventory_is_zero_unless_backorders_are_enabled(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = create_simple_product(json!({})).await?;
    ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .delete()
        .await?;
    let count = Order::query().count().await?;
    assert!(buy(&product, 1).await.unwrap_err().is::<InsufficientInventory>());
    assert_eq!(Order::query().count().await?, count);
    assert_eq!(quantities(&product).await?, (0, 0));
    set_config(&[("catalog.inventory.stock_options.back_orders", json!("1"))]).await?;
    buy(&product, 1).await?;
    assert_eq!(quantities(&product).await?, (0, 1));
    Ok(())
}

#[laravel::test]
async fn missing_shipment_stock_keeps_the_order_and_its_reservation(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = create_simple_product(json!({})).await?;
    let order = buy(&product, 2).await?;
    ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .delete()
        .await?;
    let error = ship_order(&order, vec![], None).await.unwrap_err();
    assert!(error.is::<InsufficientInventory>(), "{error}");
    let line = order.items().first_or_fail().await?;
    assert_eq!((line.qty_shipped.unwrap_or_default(), line.qty_reserved), (0, Some(2)));
    assert_eq!(quantities(&product).await?, (0, 2));
    assert_eq!(Order::find_or_fail(order.id).await?.status, order.status);
    assert_eq!(order.shipments().count().await?, 0);
    set_config(&[("catalog.inventory.stock_options.back_orders", json!("1"))]).await?;
    ship_order(&order, vec![], None).await?;
    assert_eq!(quantities(&product).await?, (0, 0));
    Ok(())
}

#[laravel::test]
async fn unmanaged_product_needs_no_inventory(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = create_simple_product(
        json!({"manage_stock":{"boolean_value":false, "channel": default_channel().await?.code}}),
    )
    .await?;
    ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .delete()
        .await?;
    let order = buy(&product, 1).await?;
    assert_eq!(quantities(&product).await?, (0, 0));
    assert!(orders::cancel(&order).await?);
    Ok(())
}

async fn refund(order: &Order, item: &OrderItem, qty: i32) -> laravel::Result<()> {
    refunds::create(NewRefund {
        order_id: order.id,
        refund: NewRefundItems {
            items: vec![(item.id, qty)],
            ..Default::default()
        },
    })
    .await?;
    Ok(())
}

fn manual_receipt_shop() -> Application {
    app::testing::configure()
        .with_envs([("RR_RESTOCK_REFUNDED_SHIPMENTS", "false")])
        .create()
}

#[laravel::test(app = manual_receipt_shop)]
async fn credit_for_the_last_shipped_unit_is_not_a_physical_receipt(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = set_product_stock(&create_simple_product(json!({})).await?, 1).await?;
    let order = buy(&product, 1).await?;
    let item = order.items().first_or_fail().await?;
    invoice_order(&order, vec![(item.id, 1)], None, None).await?;
    ship_order(&order, vec![(item.id, 1)], None).await?;
    assert_eq!(quantities(&product).await?, (0, 0));
    refund(&order, &item, 1).await?;
    assert_eq!(OrderItem::find_or_fail(item.id).await?.qty_refunded, Some(1));
    assert!(refund(&order, &item, 1).await.is_err());
    assert_eq!(quantities(&product).await?, (0, 0));
    assert!(buy(&product, 1).await.unwrap_err().is::<InsufficientInventory>());
    Ok(())
}

#[laravel::test(app = manual_receipt_shop)]
async fn mixed_credit_releases_only_this_lines_unshipped_reservation(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = set_product_stock(&create_simple_product(json!({})).await?, 4).await?;
    let held = buy(&product, 1).await?.items().first_or_fail().await?;
    let order = buy(&product, 2).await?;
    let item = order.items().first_or_fail().await?;
    invoice_order(&order, vec![(item.id, 2)], None, None).await?;
    ship_order(&order, vec![(item.id, 1)], None).await?;
    assert_eq!(quantities(&product).await?, (3, 2));
    refund(&order, &item, 2).await?;
    assert_eq!(quantities(&product).await?, (3, 1));
    assert_eq!(OrderItem::find_or_fail(held.id).await?.qty_reserved, Some(1));
    assert_eq!(OrderItem::find_or_fail(item.id).await?.qty_reserved, Some(0));
    Ok(())
}

#[laravel::test]
async fn partial_operations_only_release_their_own_units(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = set_product_stock(&create_simple_product(json!({})).await?, 6).await?;
    buy(&product, 1).await?;
    let order = buy(&product, 4).await?;
    let item = order.items().first_or_fail().await?;
    order_items::manage_inventory(&item).await?;
    assert_eq!(quantities(&product).await?, (6, 5));
    invoice_order(&order, vec![(item.id, 3)], None, None).await?;
    ship_order(&order, vec![(item.id, 2)], None).await?;
    assert_eq!(quantities(&product).await?, (4, 3));
    assert!(orders::cancel(&order).await?);
    assert!(!orders::cancel(&order).await?);
    assert_eq!(quantities(&product).await?, (4, 2));
    refund(&order, &item, 1).await?;
    assert_eq!(quantities(&product).await?, (4, 1));
    refund(&order, &item, 1).await?;
    assert_eq!(quantities(&product).await?, (5, 1));
    refund(&order, &item, 1).await?;
    assert!(refund(&order, &item, 1).await.is_err());
    assert_eq!(quantities(&product).await?, (6, 1));
    Ok(())
}

#[laravel::test]
async fn variant_refunds_reindex_the_child_and_keep_the_other_reservation(_app: Application) -> laravel::Result<()> {
    composite_refunds("configurable", 1, 0).await
}

#[laravel::test]
async fn bundle_refunds_reindex_the_child_and_keep_the_other_reservation(_app: Application) -> laravel::Result<()> {
    composite_refunds("bundle", 2, 6).await
}

async fn composite_refunds(kind: &str, units: i32, child_qty: i32) -> laravel::Result<()> {
    let _mail = mail::fake();
    let channel = default_channel().await?;
    let total = 3 * units + 1;
    let child = set_product_stock(&create_simple_product(json!({})).await?, total).await?;
    let parent = create!(Product::factory() { r#type: kind }).await?;
    let order = order_creation::create(&json!({
        "channel_id": channel.id, "payment": {"method": "cash"},
        "billing_address": {}, "shipping_address": {"address_type": "cart_shipping"},
        "items": [{
            "product_id": parent.id, "type": kind, "qty_ordered": 3, "sku": parent.sku,
            "children": [{"product_id": child.id, "type": "simple", "qty_ordered": child_qty, "sku": child.sku}]
        }]
    }))
    .await?;
    buy(&child, 1).await?;
    let item = order.items().first_or_fail().await?;
    invoice_order(&order, vec![(item.id, 2)], None, None).await?;
    ship_order(&order, vec![(item.id, 1)], None).await?;
    assert!(orders::cancel(&order).await?);

    // The first refund releases unshipped units. The second returns shipped units to stock.
    for expected_stock in [total - units, total] {
        refund(&order, &item, 1).await?;
        assert_eq!(quantities(&child).await?, (expected_stock, 1));
        let indexed = ProductInventoryIndex::query()
            .filter(ProductInventoryIndex::product_id.eq(child.id))
            .filter(ProductInventoryIndex::channel_id.eq(channel.id))
            .first_or_fail()
            .await?;
        assert_eq!(indexed.qty, expected_stock - 1);
    }
    Ok(())
}

#[laravel::test]
async fn legacy_lines_cannot_release_known_holds_or_their_unshipped_invoiced_units(
    _app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = set_product_stock(&create_simple_product(json!({})).await?, 4).await?;
    let old = buy(&product, 2).await?;
    let item = old.items().first_or_fail().await?;
    invoice_order(&old, vec![(item.id, 1)], None, None).await?;
    let id = item.id;
    db::query!("UPDATE order_items SET qty_reserved = NULL WHERE id = {id}")
        .statement()
        .await?;
    buy(&product, 1).await?;
    assert!(orders::cancel(&old).await?);
    assert_eq!(quantities(&product).await?, (4, 2));
    assert_eq!(OrderItem::find_or_fail(item.id).await?.qty_reserved, Some(1));

    let untracked = create_order(json!({}), vec![OrderItemEntry::of(product.clone())], None).await?;
    assert!(orders::cancel(&untracked).await?);
    assert_eq!(quantities(&product).await?, (4, 2));
    Ok(())
}

#[laravel::test]
async fn virtual_refund_does_not_release_another_orders_units(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let product = set_product_stock(&create_virtual_product(json!({})).await?, 4).await?;
    buy(&product, 1).await?;
    let order = buy(&product, 2).await?;
    let item = order.items().first_or_fail().await?;
    invoice_order(&order, vec![(item.id, 1)], None, None).await?;
    assert_eq!(quantities(&product).await?, (3, 2));
    refund(&order, &item, 1).await?;
    assert_eq!(quantities(&product).await?, (4, 2));
    assert!(orders::cancel(&order).await?);
    assert_eq!(quantities(&product).await?, (4, 1));
    Ok(())
}

#[laravel::test]
async fn concurrent_sales_keep_the_other_orders_reservation(app: Application) -> laravel::Result<()> {
    use laravel::config::database::{ConnectionConfig, Database, Source};

    // The test pool pins every connection inside a rollback. Use real commits on this test's
    // isolated copy, keeping the original manager alive so its slot stays exclusively leased.
    let _lease = db::manager();
    let database = db::query!("SELECT current_database()")
        .scalar::<String>()
        .await?
        .unwrap();
    let connection = db::default_connection()?;
    let Source::Url(url) = &connection.configuration().source else {
        panic!("expected PostgreSQL URL")
    };
    let (base, options) = url.split_once('?').unwrap_or((url, ""));
    let (host, _) = base.rsplit_once('/').unwrap();
    let mut config = Database::default();
    config.add_connection(
        "postgres",
        ConnectionConfig::new(format!("{host}/{database}?{options}")),
    );
    app.swap(db::DatabaseManager::new(&config, env!("CARGO_MANIFEST_DIR")));
    assert_eq!(
        db::query!("SELECT current_database()").scalar::<String>().await?,
        Some(database)
    );

    let _events = laravel::event::fake();
    let connection = db::default_connection()?;
    let (product, a) = connection
        .transaction(async |_| {
            let product = set_product_stock(&create_simple_product(json!({})).await?, 2).await?;
            let a = buy(&product, 1).await?;
            Ok((product, a))
        })
        .await?;
    let mut purchase = connection.begin().await?;
    let b = purchase.scope(async |_| buy(&product, 1).await).await?;

    while_locked(purchase, async || {
        assert!(orders::cancel(&a).await?);
        assert_eq!(quantities(&product).await?, (2, 1));
        assert!(buy(&product, 2).await.unwrap_err().is::<InsufficientInventory>());
        Ok(())
    })
    .await?;

    let last = set_product_stock(&create_simple_product(json!({})).await?, 1).await?;
    let mut first = connection.begin().await?;
    let d = first.scope(async |_| buy(&last, 1).await).await?;
    while_locked(first, async || {
        assert!(buy(&last, 1).await.unwrap_err().is::<InsufficientInventory>());
        assert_eq!(quantities(&last).await?, (1, 1));
        Ok(())
    })
    .await?;

    let mut cancel = connection.begin().await?;
    assert!(cancel.scope(async |_| orders::cancel(&a).await).await?);
    while_locked(cancel, async || {
        assert!(!orders::cancel(&a).await?);
        assert_eq!(quantities(&product).await?, (2, 1));
        Ok(())
    })
    .await?;

    let item = b.items().first_or_fail().await?;
    invoice_order(&b, vec![], None, None).await?;
    let mut shipment = connection.begin().await?;
    shipment.scope(async |_| ship_order(&b, vec![], None).await).await?;
    while_locked(shipment, async || {
        buy(&product, 1).await?;
        assert_eq!(quantities(&product).await?, (1, 1));
        Ok(())
    })
    .await?;

    let mut credit = connection.begin().await?;
    credit.scope(async |_| refund(&b, &item, 1).await).await?;
    while_locked(credit, async || {
        buy(&product, 2).await?;
        assert_eq!(quantities(&product).await?, (2, 2));
        Ok(())
    })
    .await?;

    let digital = set_product_stock(&create_virtual_product(json!({})).await?, 2).await?;
    let c = buy(&digital, 1).await?;
    let mut invoice = connection.begin().await?;
    invoice
        .scope(async |_| invoice_order(&c, vec![], None, None).await)
        .await?;
    while_locked(invoice, async || {
        buy(&digital, 1).await?;
        assert_eq!(quantities(&digital).await?, (1, 1));
        Ok(())
    })
    .await?;

    connection
        .transaction(async |_| {
            Order::query()
                .filter(Order::id.is_in([a.id, b.id, c.id, d.id]))
                .delete()
                .await?;
            Product::query()
                .filter(Product::id.is_in([product.id, digital.id, last.id]))
                .delete()
                .await?;
            Ok(())
        })
        .await?;
    Ok(())
}

// The waiting transaction observes the committed result, then rolls back its own changes.
async fn while_locked(
    tx: db::Transaction<'_>,
    action: impl AsyncFnOnce() -> laravel::Result<()>,
) -> laravel::Result<()> {
    let mut waiting = db::begin().await?;
    let pid = db::query!(waiting, "SELECT pg_backend_pid()")
        .scalar::<i32>()
        .await?
        .unwrap();
    db::query!(waiting, "SET LOCAL lock_timeout = '6s'").statement().await?;
    let (committed, result) = tokio::join!(commit_when_blocked(tx, pid), waiting.scope(async |_| action().await));
    committed?;
    waiting.rollback().await?;
    result
}

async fn commit_when_blocked(mut tx: db::Transaction<'_>, waiter: i32) -> laravel::Result<()> {
    for _ in 0..400 {
        if db::query!(tx, "SELECT pg_backend_pid() = ANY(pg_blocking_pids({waiter}))")
            .scalar::<bool>()
            .await?
            == Some(true)
        {
            return tx.commit().await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    tx.rollback().await?;
    panic!("the competing PostgreSQL session never blocked");
}
