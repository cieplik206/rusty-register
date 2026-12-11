//! Port of `packages/Webkul/Admin/tests/Feature/Sales/ShipmentTest.php`.

use app::models::product::{Product, ProductInventory, ProductOrderedInventory};
use app::models::sales::{Invoice, Order, Shipment};
use app::shop::mail::ShippedNotification;
use app::support::translator::trans;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::get_json;
use crate::support::order::{OrderItemEntry, create_order, default_inventory_source_id, invoice_order, ship_order};
use crate::support::product::{create_simple_product, create_virtual_product, fresh};
use crate::support::{
    admin_session, assert_see_text, fake, form_fields, login_as_admin, route, route_with, set_config,
};

/// `productInStock($qty)`: a simple product holding the given stock in the default inventory
/// source.
async fn product_in_stock(qty: i32) -> laravel::Result<Product> {
    let product = create_simple_product(json!({})).await?;

    update!(ProductInventory::query().filter(ProductInventory::product_id.eq(product.id)) { qty: qty }).await?;

    fresh(&product).await
}

/// `shipmentPayload($orderItemId, $qty, $sourceId)`: the shipment payload shipping the given
/// quantity of an order item from the default source.
async fn shipment_payload(order_item_id: u32, qty: i32, source_id: Option<u32>) -> laravel::Result<Value> {
    let source_id = match source_id {
        Some(source_id) => source_id,
        None => default_inventory_source_id().await?,
    };

    let track_number = fake(|fake| fake.uuid().to_string());

    Ok(json!({
        "shipment": {
            "source": source_id,
            "carrier_title": "Free Shipping",
            "track_number": track_number,
            "items": { order_item_id.to_string(): { source_id.to_string(): qty } },
        },
    }))
}

/// `createOrder(items: [['product' => $product, ...$attributes]])`.
async fn order_of(product: Product, attributes: Value) -> laravel::Result<Order> {
    create_order(json!({}), vec![OrderItemEntry::with(Some(product), attributes)], None).await
}

// Index

#[laravel::test]
async fn should_return_the_shipments_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.shipments.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.shipments.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_shipments_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.shipments.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_ship_the_ordered_quantity_record_it_on_the_item_and_take_it_from_the_inventory_source(
    app: Application,
) -> laravel::Result<()> {
    let product = product_in_stock(10).await?;

    let order = order_of(product.clone(), json!({ "qty_ordered": 2 })).await?;

    let channel_id = order.channel_id.unwrap_or_default();

    create!(ProductOrderedInventory {
        product_id: product.id,
        channel_id: channel_id,
        qty: 2,
    })
    .await?;

    let item = order.items[0].clone();

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.shipments.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(shipment_payload(item.id, 2, None).await?)
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has("success", trans("admin::app.sales.shipments.create.success", &[]));

    let shipment = Shipment::query()
        .filter(Shipment::order_id.eq(order.id))
        .first_or_fail()
        .await?;

    let source_id = default_inventory_source_id().await?;

    assert_eq!(shipment.total_qty, Some(2));
    assert_eq!(shipment.inventory_source_id, Some(source_id));

    app.assert_database_has(
        "shipment_items",
        json!({
            "shipment_id": shipment.id,
            "order_item_id": item.id,
            "qty": 2,
        }),
    )
    .await;

    app.assert_database_has(
        "order_items",
        json!({
            "id": item.id,
            "qty_shipped": 2,
        }),
    )
    .await;

    app.assert_database_has(
        "product_inventories",
        json!({
            "product_id": product.id,
            "inventory_source_id": source_id,
            "qty": 8,
        }),
    )
    .await;

    app.assert_database_has(
        "product_ordered_inventories",
        json!({
            "product_id": product.id,
            "channel_id": channel_id,
            "qty": 0,
        }),
    )
    .await;

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_PROCESSING,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_complete_the_order_once_it_is_both_invoiced_and_shipped(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 2 })).await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.shipments.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(shipment_payload(order.items[0].id, 2, None).await?)
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_COMPLETED,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_hold_the_order_in_pending_payment_when_it_ships_against_an_unpaid_invoice(
    app: Application,
) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 1 })).await?;

    invoice_order(&order, vec![], Some(Invoice::STATUS_PENDING), None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.shipments.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(shipment_payload(order.items[0].id, 1, None).await?)
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_PENDING_PAYMENT,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_ship_more_than_the_quantity_left_to_ship(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 2 })).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.shipments.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(shipment_payload(order.items[0].id, 3, None).await?))
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans("admin::app.sales.shipments.create.quantity-invalid", &[]),
        );

    app.assert_database_missing("shipments", json!({ "order_id": order.id }))
        .await;

    app.assert_database_has(
        "order_items",
        json!({
            "order_id": order.id,
            "qty_shipped": 0,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_ship_more_than_the_inventory_source_holds(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(1).await?, json!({ "qty_ordered": 2 })).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.shipments.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(shipment_payload(order.items[0].id, 2, None).await?))
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans("admin::app.sales.shipments.create.quantity-invalid", &[]),
        );

    app.assert_database_missing("shipments", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_ship_an_order_with_nothing_left_to_ship(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 1 })).await?;

    ship_order(&order, vec![], None).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.shipments.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(shipment_payload(order.items[0].id, 1, None).await?))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.shipments.create.order-error", &[]));

    assert_eq!(
        Shipment::query()
            .filter(Shipment::order_id.eq(order.id))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_ship_an_order_made_of_non_stockable_items(app: Application) -> laravel::Result<()> {
    let order = order_of(create_virtual_product(json!({})).await?, json!({})).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.shipments.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(shipment_payload(order.items[0].id, 1, None).await?))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.shipments.create.order-error", &[]));

    app.assert_database_missing("shipments", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_shipment_and_send_email_notifications(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_shipment",
        json!(1),
    )])
    .await?;

    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 2 })).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.shipments.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(shipment_payload(order.items[0].id, 1, None).await?)
        .await
        .assert_redirect();

    app.assert_database_has("shipments", json!({ "order_id": order.id }))
        .await;

    let email = order.customer_email.clone().unwrap_or_default();
    mail.assert_queued_where::<ShippedNotification>(|queued| queued.has_to(&email));
    Ok(())
}

#[laravel::test]
async fn should_mark_only_the_shipment_it_mails_as_emailed_leaving_every_other_shipment_as_it_was(
    app: Application,
) -> laravel::Result<()> {
    let _mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_shipment",
        json!(0),
    )])
    .await?;

    let earlier = ship_order(
        &order_of(product_in_stock(10).await?, json!({ "qty_ordered": 1 })).await?,
        vec![],
        None,
    )
    .await?;

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_shipment",
        json!(1),
    )])
    .await?;

    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 2 })).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.shipments.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(shipment_payload(order.items[0].id, 1, None).await?)
        .await
        .assert_redirect();

    let shipment = Shipment::query()
        .filter(Shipment::order_id.eq(order.id))
        .first_or_fail()
        .await?;

    assert!(shipment.email_sent);
    assert!(
        !earlier
            .fresh()
            .await?
            .expect("the earlier record still exists")
            .email_sent
    );
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_shipment_source_is_missing_on_store(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({})).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.shipments.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["shipment.source"]);
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_shipment_view_page(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 2 })).await?;

    let shipment = ship_order(&order, vec![], None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.sales.shipments.view", vec![shipment.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.sales.shipments.view.title",
            &[("shipment_id", shipment.id.to_string().as_str())],
        ),
    );
    assert_see_text(&response, shipment.track_number.as_deref().unwrap_or_default());
    Ok(())
}

// Not a port: the shipment drawer on the order page enables the quantity of a source holding
// stock once that source is chosen, as Blade's `'{{ empty($sourceQty) }}' || source != '..'`
// renders it.

#[laravel::test]
async fn should_offer_the_quantity_to_ship_from_a_source_that_holds_stock(app: Application) -> laravel::Result<()> {
    let order = order_of(product_in_stock(10).await?, json!({ "qty_ordered": 2 })).await?;

    invoice_order(&order, vec![], None, None).await?;

    let source_id = default_inventory_source_id().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let props = crate::support::page_props(&response);

    // The form offers the source, with its stock...
    assert!(
        crate::support::values_under(&props["order"]["channel"], "inventory_sources")
            .iter()
            .flat_map(|sources| sources.as_array().cloned().unwrap_or_default())
            .any(|source| source["id"] == json!(source_id)),
        "the form offers the source {source_id}"
    );
    assert!(
        crate::support::values_under(&props, "inventory_source_qtys")
            .iter()
            .any(|qtys| qtys[source_id.to_string()] == json!(10)),
        "the source holds 10"
    );
    // ...and enables the quantity to ship once that source, holding stock, is chosen.
    crate::support::assert_screen_source_contains("Admin/Sales/Orders/View", "|| source != inventorySource?.id\"");
    Ok(())
}
