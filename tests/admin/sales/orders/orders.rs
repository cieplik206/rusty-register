//! Port of `packages/Webkul/Admin/tests/Feature/Sales/Orders/OrdersTest.php`.

use app::models::checkout::Cart;
use app::models::product::ProductOrderedInventory;
use app::models::sales::Order;
use app::shop::mail::CommentedNotification;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sales::{datagrid, get_json, params};
use crate::support::order::{OrderItemEntry, create_guest_order, create_order, invoice_order};
use crate::support::product::create_simple_product;
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

async fn default_order() -> laravel::Result<Order> {
    create_order(json!({}), vec![OrderItemEntry::default()], None).await
}

// Index

#[laravel::test]
async fn should_return_the_orders_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.orders.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.orders.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_orders_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.orders.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

#[laravel::test]
async fn should_list_an_order_in_the_orders_datagrid_by_its_increment_id(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    datagrid(app.get(route_with(
        "admin.sales.orders.index",
        params(json!({ "filters": { "increment_id": [order.increment_id] } })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("meta.total", 1)
    .assert_json_path("records.0.id", order.id)
    .assert_json_path("records.0.customer_email", &order.customer_email);
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_order_view_page(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.sales.orders.view.title",
            &[("order_id", order.increment_id.as_str())],
        ),
    );
    assert_see_text(&response, order.customer_email.as_deref().unwrap_or_default());
    Ok(())
}

#[laravel::test]
async fn should_return_not_found_for_an_order_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let last: Option<u32> = Order::query().max(Order::id).await?;

    app.get(route_with(
        "admin.sales.orders.view",
        vec![(last.unwrap_or(0) + 1).into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_not_found();
    Ok(())
}

// Cancel

#[laravel::test]
async fn should_cancel_a_pending_order_mark_its_items_canceled_and_release_the_ordered_stock(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    let channel_id = order.channel_id.unwrap_or_default();

    create!(ProductOrderedInventory {
        product_id: product.id,
        channel_id: channel_id,
        qty: 2,
    })
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.orders.cancel", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has("success", trans("admin::app.sales.orders.view.cancel-success", &[]));

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_CANCELED,
        }),
    )
    .await;

    app.assert_database_has(
        "order_items",
        json!({
            "order_id": order.id,
            "qty_canceled": 2,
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
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_cancel_an_order_whose_items_are_already_invoiced(app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.orders.cancel", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has("error", trans("admin::app.sales.orders.view.cancel-error", &[]));

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_PROCESSING,
        }),
    )
    .await;

    app.assert_database_has(
        "order_items",
        json!({
            "order_id": order.id,
            "qty_canceled": 0,
        }),
    )
    .await;
    Ok(())
}

// Comment

#[laravel::test]
async fn should_add_a_comment_to_an_order(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    let comment = fake(|fake| fake.sentence());

    get_json(app.post(route_with("admin.sales.orders.comment", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({ "comment": comment }))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has("success", trans("admin::app.sales.orders.view.comment-success", &[]));

    app.assert_database_has(
        "order_comments",
        json!({
            "order_id": order.id,
            "comment": comment,
            "customer_notified": false,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_add_a_comment_and_notify_the_customer(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();

    let order = default_order().await?;

    let admin = login_as_admin().await?;

    let comment = fake(|fake| fake.sentence());

    get_json(app.post(route_with("admin.sales.orders.comment", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "comment": comment,
            "customer_notified": 1,
        }))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_has(
        "order_comments",
        json!({
            "order_id": order.id,
            "comment": comment,
            "customer_notified": true,
        }),
    )
    .await;

    let email = order.customer_email.clone().unwrap_or_default();
    mail.assert_queued_where::<CommentedNotification>(|queued| queued.has_to(&email));
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_comment_is_missing(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.orders.comment", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["comment"]);

    app.assert_database_missing("order_comments", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

// Search

#[laravel::test]
async fn should_search_orders_by_customer_email_regardless_of_case(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    let email = order.customer_email.clone().unwrap_or_default();

    app.get(route_with(
        "admin.sales.orders.search",
        params(json!({ "query": email.to_uppercase() })),
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_fragment(json!({ "customer_email": email }));
    Ok(())
}

#[laravel::test]
async fn should_search_orders_by_their_increment_id(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.sales.orders.search",
        params(json!({ "query": order.increment_id })),
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.0.id", order.id);
    Ok(())
}

// Reorder

#[laravel::test]
async fn should_build_an_inactive_cart_holding_the_items_of_the_order_for_its_customer(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.sales.orders.reorder", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    let cart = Cart::query()
        .filter(Cart::customer_id.eq(order.customer_id))
        .order_by(Cart::id.desc())
        .first_or_fail()
        .await?;

    response.assert_redirect_to(route_with("admin.sales.orders.create", vec![cart.id.into()]));

    assert!(!cart.is_active.unwrap_or(false));

    app.assert_database_has(
        "cart_items",
        json!({
            "cart_id": cart.id,
            "product_id": product.id,
            "quantity": 2,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_reorder_a_guest_order(app: Application) -> laravel::Result<()> {
    let order = create_guest_order(json!({}), vec![OrderItemEntry::default()]).await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.sales.orders.reorder", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has(
            "error",
            trans("admin::app.sales.orders.view.reorder-customer-missing", &[]),
        );

    app.assert_database_missing("cart", json!({ "customer_email": order.customer_email }))
        .await;
    Ok(())
}
