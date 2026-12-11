//! Port of `packages/Webkul/Shop/tests/Feature/Customers/OrdersTest.php`.

use app::models::customer::Customer;
use app::models::sales::Order;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::checkout::first_order_item;
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::create_simple_product;
use crate::support::shop::Shopper;
use crate::support::{assert_see_text, route, route_with};

// Index

#[laravel::test]
async fn should_return_the_customer_orders_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.orders.index")))
        .await;
    response.assert_ok();

    assert_see_text(&response, &trans("shop::app.customers.account.orders.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_list_only_the_orders_of_the_signed_in_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], Some(customer.clone())).await?;

    create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(
            shopper
                .get(route("shop.customers.account.orders.index"))
                .header("content-type", "application/json")
                .header("accept", "application/json")
                .header("X-Requested-With", "XMLHttpRequest"),
        )
        .await;
    response.assert_ok();

    let ids: Vec<u64> = response.json()["records"]
        .as_array()
        .map(|records| records.iter().filter_map(|record| record["id"].as_u64()).collect())
        .unwrap_or_default();

    assert_eq!(ids, vec![u64::from(order.id)]);
    Ok(())
}

// View

#[laravel::test]
async fn should_show_an_order_to_the_customer_who_placed_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], Some(customer.clone())).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route_with("shop.customers.account.orders.view", vec![order.id.into()])))
        .await;
    response.assert_ok();

    assert_see_text(&response, &order.increment_id);
    assert_see_text(&response, &first_order_item(&order).await?.name.unwrap_or_default());
    Ok(())
}

#[laravel::test]
async fn should_not_show_the_order_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(route_with("shop.customers.account.orders.view", vec![order.id.into()])))
        .await
        .assert_not_found();
    Ok(())
}

// Cancel

#[laravel::test]
async fn should_cancel_a_pending_order_and_mark_its_items_canceled(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        Some(customer.clone()),
    )
    .await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.post(route_with(
            "shop.customers.account.orders.cancel",
            vec![order.id.into()],
        )))
        .await;
    response.assert_redirect().assert_session_present("success");

    app.assert_database_has("orders", json!({ "id": order.id, "status": Order::STATUS_CANCELED }))
        .await;

    app.assert_database_has("order_items", json!({ "order_id": order.id, "qty_canceled": 2 }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_cancel_an_order_that_has_already_been_invoiced(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::of(create_simple_product(json!({})).await?)],
        Some(customer.clone()),
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.post(route_with(
            "shop.customers.account.orders.cancel",
            vec![order.id.into()],
        )))
        .await;
    response.assert_redirect().assert_session_present("error");

    app.assert_database_has("orders", json!({ "id": order.id, "status": Order::STATUS_PROCESSING }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_cancel_the_order_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.post(route_with(
            "shop.customers.account.orders.cancel",
            vec![order.id.into()],
        )))
        .await
        .assert_not_found();

    app.assert_database_has("orders", json!({ "id": order.id, "status": Order::STATUS_PENDING }))
        .await;
    Ok(())
}

// Reorder

#[laravel::test]
async fn should_put_the_items_of_a_previous_order_back_into_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({ "status": Order::STATUS_COMPLETED }),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 2 }))],
        Some(customer.clone()),
    )
    .await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.orders.reorder",
            vec![order.id.into()],
        )))
        .await
        .assert_redirect_to(route("shop.checkout.cart.index"));

    shopper.assert_cart_has_product(product.id, 2).await;
    Ok(())
}

#[laravel::test]
async fn should_not_reorder_the_order_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let order = create_order(
        json!({ "status": Order::STATUS_COMPLETED }),
        vec![OrderItemEntry::of(create_simple_product(json!({})).await?)],
        None,
    )
    .await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.orders.reorder",
            vec![order.id.into()],
        )))
        .await
        .assert_not_found();

    shopper.assert_cart_is_empty().await;
    Ok(())
}

// Invoice

#[laravel::test]
async fn should_let_the_customer_download_the_invoice_of_their_order(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], Some(customer.clone())).await?;

    let invoice = invoice_order(&order, vec![], None, None).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.orders.print_invoice",
            vec![invoice.id.into()],
        )))
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf");
    Ok(())
}

#[laravel::test]
async fn should_not_serve_the_invoice_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let invoice = invoice_order(
        &create_order(json!({}), vec![OrderItemEntry::default()], None).await?,
        vec![],
        None,
        None,
    )
    .await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.orders.print_invoice",
            vec![invoice.id.into()],
        )))
        .await
        .assert_not_found();
    Ok(())
}
