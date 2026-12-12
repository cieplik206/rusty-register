//! Orders paid with a method whose package is since removed: the core ships no payment method, so
//! an application without payment packages still shows, filters and reports what they were paid
//! with, from the title stored on the order.

use app::models::sales::{Order, OrderPayment};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{datagrid, params};
use crate::support::order::create_order;
use crate::support::{admin_session, login_as_admin, page_props, route, route_with};

const TITLE: &str = "Cash On Delivery (2025)";

/// An order paid with cash on delivery, while its package was installed.
async fn order_paid_with_a_removed_method() -> laravel::Result<Order> {
    let order = create_order(
        json!({ "payment_method": "cashondelivery" }),
        vec![Default::default()],
        None,
    )
    .await?;

    update!(OrderPayment::query().filter(OrderPayment::order_id.eq(order.id)) { method_title: Some(TITLE.to_owned()) })
        .await?;

    Ok(order)
}

#[laravel::test]
async fn should_show_the_stored_payment_title_of_an_order_whose_method_was_removed(
    app: Application,
) -> laravel::Result<()> {
    assert!(
        app::payment::gateways::all().is_empty(),
        "no payment package is installed"
    );

    let order = order_paid_with_a_removed_method().await?;
    let admin = login_as_admin().await?;

    let view = app
        .get(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .await;
    view.assert_ok();
    let props = page_props(&view);
    assert_eq!(props["order"]["payment_title"], json!(TITLE));
    // Its instructions came from its package's settings, which no package reads any more.
    assert_eq!(props["order"]["payment_additional_details"], json!([]));

    datagrid(app.get(route_with(
        "admin.sales.orders.index",
        params(json!({ "filters": { "increment_id": [order.increment_id] } })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("meta.total", 1)
    .assert_json_path("records.0.method", TITLE);

    Ok(())
}

#[laravel::test]
async fn should_offer_the_method_of_past_orders_in_the_cart_rule_conditions(_app: Application) -> laravel::Result<()> {
    order_paid_with_a_removed_method().await?;

    let attributes = app::cart_rule::cart_rules::condition_attributes().await?;
    let options = attributes
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["children"].as_array().cloned().unwrap_or_default())
        .find(|attribute| attribute["key"] == "cart|payment_method")
        .map(|attribute| attribute["options"].clone())
        .unwrap_or(Value::Null);

    assert_eq!(options, json!([{ "id": "cashondelivery", "admin_name": TITLE }]));
    Ok(())
}

#[laravel::test]
async fn should_list_no_payment_method_for_manual_transactions_without_payment_packages(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let index = app
        .get(route("admin.sales.transactions.index"))
        .with_session(admin_session(&admin))
        .await;
    index.assert_ok();
    assert_eq!(page_props(&index)["paymentMethods"], json!([]));
    Ok(())
}
