//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RefundTest.php`.

use app::models::product::ProductInventory;
use app::models::sales::{Order, Refund};
use app::shop::mail::RefundedNotification;
use app::support::core;
use app::support::translator::trans;
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::get_json;
use crate::support::order::{OrderItemEntry, create_order, invoice_order, ship_order};
use crate::support::product::create_simple_product;
use crate::support::{
    admin_session, assert_price, assert_see_text, form_fields, login_as_admin, merge, route, route_with, set_config,
};

/// `invoicedOrder($qty, $price)`: an invoiced order for the given quantity of a simple product at
/// the given unit price. PHP defaults to two at `50`.
async fn invoiced_order(qty: i32, price: f64) -> laravel::Result<Order> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": qty, "price": price }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    order.refresh().await?;
    order.load(Order::items).await?;

    Ok(order)
}

/// `refundPayload($orderItemId, $qty, $overrides)`: the refund payload for the given quantity of an
/// order item.
fn refund_payload(order_item_id: u32, qty: Value, overrides: Value) -> Value {
    json!({
        "refund": merge(
            json!({
                "items": { order_item_id.to_string(): qty },
                "shipping": 0,
                "adjustment_refund": 0,
                "adjustment_fee": 0,
            }),
            overrides,
        ),
    })
}

/// `(float) $decimal`.
fn float(value: &Option<Decimal>) -> f64 {
    value
        .as_ref()
        .map(|value| value.to_string().parse().unwrap_or_default())
        .unwrap_or_default()
}

/// `Refund::query()->where('order_id', $order->id)->firstOrFail()`.
async fn refund_of(order: &Order) -> laravel::Result<Refund> {
    Refund::query()
        .filter(Refund::order_id.eq(Some(order.id)))
        .first_or_fail()
        .await
}

// Index

#[laravel::test]
async fn should_return_the_refunds_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.refunds.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.refunds.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_refunds_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.refunds.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_refund_the_invoiced_quantity_record_it_on_the_item_and_close_the_order_when_nothing_is_left(
    app: Application,
) -> laravel::Result<()> {
    let mut order = invoiced_order(2, 50.0).await?;

    let item = order.items[0].clone();

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(item.id, json!(2), json!({})))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has("success", trans("admin::app.sales.refunds.create.create-success", &[]));

    let refund = refund_of(&order).await?;

    assert_eq!(refund.total_qty, Some(2));
    assert_price(100.0, float(&refund.sub_total), None);
    assert_price(100.0, float(&refund.grand_total), None);

    app.assert_database_has(
        "refund_items",
        json!({
            "refund_id": refund.id,
            "order_item_id": item.id,
            "qty": 2,
        }),
    )
    .await;

    app.assert_database_has(
        "order_items",
        json!({
            "id": item.id,
            "qty_refunded": 2,
        }),
    )
    .await;

    order.refresh().await?;

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_CLOSED));
    assert_price(100.0, float(&order.grand_total_refunded), None);
    Ok(())
}

#[laravel::test]
async fn should_keep_the_order_open_after_a_partial_refund(app: Application) -> laravel::Result<()> {
    let mut order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(order.items[0].id, json!(1), json!({})))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_has(
        "order_items",
        json!({
            "order_id": order.id,
            "qty_refunded": 1,
        }),
    )
    .await;

    order.refresh().await?;

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_price(50.0, float(&order.grand_total_refunded), None);
    Ok(())
}

#[laravel::test]
async fn should_subtract_an_adjustment_fee_from_the_refund_total(app: Application) -> laravel::Result<()> {
    let mut order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(
            order.items[0].id,
            json!(1),
            json!({ "adjustment_fee": 5 }),
        ))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    let refund = refund_of(&order).await?;

    assert_price(5.0, float(&refund.base_adjustment_fee), None);
    assert_price(45.0, float(&refund.grand_total), None);

    order.refresh().await?;
    assert_price(45.0, float(&order.grand_total_refunded), None);
    Ok(())
}

#[laravel::test]
async fn should_return_the_refunded_quantity_of_a_shipped_product_to_its_inventory_source(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    update!(ProductInventory::query().filter(ProductInventory::product_id.eq(product.id)) { qty: 10 }).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(product.clone()),
            json!({ "qty_ordered": 2, "price": 50 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    ship_order(&order, vec![], None).await?;

    app.assert_database_has(
        "product_inventories",
        json!({
            "product_id": product.id,
            "qty": 8,
        }),
    )
    .await;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(order.items[0].id, json!(2), json!({})))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_has(
        "product_inventories",
        json!({
            "product_id": product.id,
            "qty": 10,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_refund_of_more_than_the_quantity_left_to_refund(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(refund_payload(order.items[0].id, json!(3), json!({}))))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.refunds.create.invalid-qty", &[]));

    app.assert_database_missing("refunds", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_refund_that_exceeds_the_amount_still_refundable(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    let amount = core::load().await?.format_base_price(Some(1050.0));

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(refund_payload(
            order.items[0].id,
            json!(1),
            json!({ "adjustment_refund": 1000 }),
        )))
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans(
                "admin::app.sales.refunds.create.refund-limit-error",
                &[("amount", amount.as_str())],
            ),
        );

    app.assert_database_missing("refunds", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_refund_that_adds_up_to_nothing(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(refund_payload(order.items[0].id, json!(0), json!({}))))
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans("admin::app.sales.refunds.create.invalid-refund-amount-error", &[]),
        );

    app.assert_database_missing("refunds", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_refund_an_order_that_has_not_been_invoiced(app: Application) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.refunds.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(refund_payload(order.items[0].id, json!(1), json!({}))))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.refunds.create.creation-error", &[]));

    app.assert_database_missing("refunds", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_refund_and_send_email_notification(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_refund",
        json!(1),
    )])
    .await?;

    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(order.items[0].id, json!(1), json!({})))
        .await
        .assert_redirect();

    app.assert_database_has("refunds", json!({ "order_id": order.id }))
        .await;

    let email = order.customer_email.clone().unwrap_or_default();
    mail.assert_queued_where::<RefundedNotification>(|queued| queued.has_to(&email));
    Ok(())
}

#[laravel::test]
async fn should_mark_only_the_refund_it_mails_as_emailed_leaving_every_other_refund_as_it_was(
    app: Application,
) -> laravel::Result<()> {
    let _mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_refund",
        json!(0),
    )])
    .await?;

    let earlier_order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![earlier_order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(earlier_order.items[0].id, json!(1), json!({})))
        .await
        .assert_redirect();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_refund",
        json!(1),
    )])
    .await?;

    let order = invoiced_order(2, 50.0).await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(order.items[0].id, json!(1), json!({})))
        .await
        .assert_redirect();

    let earlier = refund_of(&earlier_order).await?;

    let refund = refund_of(&order).await?;

    assert!(refund.email_sent);
    assert!(!earlier.email_sent);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_a_refund_item_quantity_is_not_numeric(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    let item_id = order.items[0].id;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(
            item_id,
            json!(1),
            json!({ "items": { item_id.to_string(): "invalid" } }),
        ))
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("refund.items.{item_id}")]);
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_refund_view_page(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(refund_payload(order.items[0].id, json!(1), json!({})))
        .await;

    let refund = refund_of(&order).await?;

    let response = app
        .get(route_with("admin.sales.refunds.view", vec![refund.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.sales.refunds.view.title",
            &[("refund_id", refund.id.to_string().as_str())],
        ),
    );
    assert_see_text(&response, order.customer_email.as_deref().unwrap_or_default());
    Ok(())
}

// Update Totals

#[laravel::test]
async fn should_total_up_a_refund_before_it_is_created(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.update_totals", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "items": { order.items[0].id.to_string(): 1 },
            "shipping": 0,
            "adjustment_refund": 10,
            "adjustment_fee": 5,
        }))
        .await
        .assert_ok()
        .assert_json_path("subtotal.price", 50)
        .assert_json_path("grand_total.price", 55)
        .assert_json_path(
            "grand_total.formatted_price",
            core::load().await?.format_base_price(Some(55.0)),
        );
    Ok(())
}

#[laravel::test]
async fn should_reject_totals_for_more_than_the_quantity_left_to_refund(app: Application) -> laravel::Result<()> {
    let order = invoiced_order(2, 50.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.refunds.update_totals", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "items": { order.items[0].id.to_string(): 3 },
            "shipping": 0,
            "adjustment_refund": 0,
            "adjustment_fee": 0,
        }))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("admin::app.sales.refunds.create.invalid-qty", &[]));
    Ok(())
}
