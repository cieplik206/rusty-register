//! Port of `packages/Webkul/Admin/tests/Feature/Reporting/CustomersReportTest.php`.

use app::models::core::Channel;
use app::models::customer::{Customer, CustomerGroup};
use app::models::product::ProductReview;
use app::support::core;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{number, route_query, sum};
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::create_simple_product;
use crate::support::{admin_session, assert_price, assert_see_text, login_as_admin, route};

/// `route('admin.reporting.customers.stats', ['type' => $type, 'channel' => $channel])`.
fn stats_url(r#type: &str, channel: &str) -> String {
    route_query(
        "admin.reporting.customers.stats",
        &[("type", r#type), ("channel", channel)],
    )
}

/// `$customer->name`.
fn name(customer: &Customer) -> String {
    format!("{} {}", customer.first_name, customer.last_name)
}

// Index

#[laravel::test]
async fn should_return_the_customer_reporting_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.reporting.customers.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    for key in [
        "admin::app.reporting.customers.index.title",
        "admin::app.reporting.customers.index.customers-with-most-orders",
        "admin::app.reporting.customers.index.customers-with-most-reviews",
        "admin::app.reporting.customers.index.customers-with-most-sales",
        "admin::app.reporting.customers.index.top-customer-groups",
        "admin::app.reporting.customers.index.total-customers",
    ] {
        assert_see_text(&response, &trans(key, &[]));
    }
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_customer_reporting_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.reporting.customers.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Stats

#[laravel::test]
async fn should_return_total_customers_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let channel_id = channel.id;
    Customer::factory()
        .count(2)
        .sequence(move |customer, _, _| customer.channel_id(channel_id))
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("total-customers", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.customers.previous", 0)
        .assert_json_path("statistics.customers.current", 2)
        .assert_json_path("statistics.customers.progress", 100);

    assert_eq!(sum(&response, "statistics.over_time.current", "total"), 2.0);
    Ok(())
}

#[laravel::test]
async fn should_return_customers_with_most_reviews_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    product.channels().attach([channel.id]).await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    let (customer_id, customer_name, product_id) = (customer.id as i32, name(&customer), product.id);
    ProductReview::factory()
        .count(2)
        .sequence(move |review, _, _| {
            review
                .status("approved")
                .customer_id(customer_id)
                .name(customer_name.clone())
                .product_id(product_id)
        })
        .create()
        .await?;

    let admin = login_as_admin().await?;

    app.get(stats_url("customers-with-most-reviews", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 1)
        .assert_json_path("statistics.0.id", customer.id)
        .assert_json_path("statistics.0.email", &customer.email)
        .assert_json_path("statistics.0.reviews", 2);
    Ok(())
}

#[laravel::test]
async fn should_return_top_customer_groups_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    let admin = login_as_admin().await?;

    let group = CustomerGroup::find(customer.customer_group_id.expect("the customer has a group"))
        .await?
        .expect("the customer group exists");

    app.get(stats_url("top-customer-groups", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 1)
        .assert_json_path("statistics.0.id", group.id)
        .assert_json_path("statistics.0.group_name", &group.name)
        .assert_json_path("statistics.0.total", 1);
    Ok(())
}

#[laravel::test]
async fn should_return_customers_with_most_orders_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let customer = Customer::factory().create().await?;

    create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;
    create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;
    create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(stats_url("customers-with-most-orders", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.id", customer.id)
        .assert_json_path("statistics.0.email", &customer.email)
        .assert_json_path("statistics.0.full_name", name(&customer))
        .assert_json_path("statistics.0.orders", 2);
    Ok(())
}

#[laravel::test]
async fn should_return_customers_with_most_sales_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let customer = Customer::factory().create().await?;

    invoice_order(
        &create_order(
            json!({ "channel_id": channel.id }),
            vec![OrderItemEntry::with(None, json!({ "price": 300 }))],
            Some(customer.clone()),
        )
        .await?,
        vec![],
        None,
        None,
    )
    .await?;
    invoice_order(
        &create_order(
            json!({ "channel_id": channel.id }),
            vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
            None,
        )
        .await?,
        vec![],
        None,
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("customers-with-most-sales", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.id", customer.id)
        .assert_json_path("statistics.0.email", &customer.email)
        .assert_json_path("statistics.0.full_name", name(&customer))
        .assert_json_path(
            "statistics.0.formatted_total",
            core::load().await?.format_base_price(Some(300.0)),
        );

    assert_price(300.0, number(&response, "statistics.0.total"), None);
    assert_price(75.0, number(&response, "statistics.0.progress"), None);
    Ok(())
}
