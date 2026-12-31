//! Port of `packages/Webkul/Admin/tests/Feature/Dashboard/DashboardTest.php`.

use app::models::core::Channel;
use app::models::customer::Customer;
use app::models::product::ProductInventory;
use app::support::core;
use app::support::routes::Param;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::create_simple_product;
use crate::support::{admin_session, assert_price, assert_see_text, login_as_admin, route, route_with};

/// `route('admin.dashboard.stats', ['type' => $type, 'channel' => $channel])`.
fn stats_url(r#type: &str, channel: &str) -> String {
    route_with(
        "admin.dashboard.stats",
        vec![
            Param::Named("type".into(), r#type.into()),
            Param::Named("channel".into(), channel.into()),
        ],
    )
}

/// `$response->json($path)` as a number.
fn number(response: &TestResponse, pointer: &str) -> f64 {
    let value = response.json().pointer(pointer).cloned().unwrap_or(Value::Null);

    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        _ => panic!("expected a number at `{pointer}`, got {value}"),
    }
}

/// `collect($response->json($path))->sum($key)`.
fn sum(response: &TestResponse, pointer: &str, key: &str) -> f64 {
    response
        .json()
        .pointer(pointer)
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| match &row[key] {
                    Value::Number(number) => number.as_f64().unwrap_or_default(),
                    Value::String(text) => text.parse().unwrap_or_default(),
                    _ => 0.0,
                })
                .sum()
        })
        .unwrap_or_default()
}

// Index

#[laravel::test]
async fn should_return_the_dashboard_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.dashboard.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.dashboard.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.dashboard.index.overall-details", &[]));
    assert_see_text(&response, &trans("admin::app.dashboard.index.total-sales", &[]));
    assert_see_text(&response, &trans("admin::app.dashboard.index.today-sales", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_dashboard(app: Application) -> laravel::Result<()> {
    app.get(route("admin.dashboard.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Stats

#[laravel::test]
async fn should_return_the_overall_dashboard_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
        Some(customer),
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let core = core::load().await?;

    let response = app
        .get(stats_url("over-all", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.total_customers.current", 1)
        .assert_json_path("statistics.total_orders.current", 1)
        .assert_json_path(
            "statistics.total_sales.formatted_total",
            core.format_base_price(Some(100.0)),
        )
        .assert_json_path(
            "statistics.avg_sales.formatted_total",
            core.format_base_price(Some(100.0)),
        );

    assert_price(100.0, number(&response, "/statistics/total_sales/current"), None);
    assert_price(100.0, number(&response, "/statistics/avg_sales/current"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_the_today_dashboard_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let core = core::load().await?;

    app.get(stats_url("today", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("statistics.total_orders.current", 1)
        .assert_json_path(
            "statistics.total_sales.formatted_total",
            core.format_base_price(Some(100.0)),
        )
        .assert_json_count_at("statistics.orders", 1)
        .assert_json_path("statistics.orders.0.id", order.id)
        .assert_json_path("statistics.orders.0.increment_id", &order.increment_id)
        .assert_json_path("statistics.orders.0.customer_email", &order.customer_email)
        .assert_json_path(
            "statistics.orders.0.formatted_base_grand_total",
            core.format_base_price(Some(100.0)),
        );
    Ok(())
}

#[laravel::test]
async fn should_return_the_stock_threshold_products_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    product.channels().attach([channel.id]).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("stock-threshold-products", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_count_at("statistics", 1)
        .assert_json_path("statistics.0.id", product.id)
        .assert_json_path("statistics.0.sku", &product.sku);

    let inventories = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .get()
        .await?;
    let total_qty: i64 = inventories.iter().map(|inventory| i64::from(inventory.qty)).sum();

    assert_eq!(number(&response, "/statistics/0/total_qty"), total_qty as f64);
    Ok(())
}

#[laravel::test]
async fn should_return_the_total_sales_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let core = core::load().await?;

    let response = app
        .get(stats_url("total-sales", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.total_orders.current", 1)
        .assert_json_path(
            "statistics.total_sales.formatted_total",
            core.format_base_price(Some(100.0)),
        );

    assert_eq!(sum(&response, "/statistics/over_time", "count"), 1.0);
    assert_price(100.0, sum(&response, "/statistics/over_time", "total"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_the_top_selling_products_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(
            Some(product.clone()),
            json!({ "price": 20, "qty_ordered": 5 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let core = core::load().await?;

    let response = app
        .get(stats_url("top-selling-products", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_count_at("statistics", 1)
        .assert_json_path("statistics.0.id", product.id)
        .assert_json_path("statistics.0.name", product.attribute_value("name").await?)
        .assert_json_path("statistics.0.formatted_revenue", core.format_base_price(Some(100.0)));

    assert_price(100.0, number(&response, "/statistics/0/revenue"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_the_top_customers_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let customer = Customer::factory().create().await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
        Some(customer.clone()),
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let core = core::load().await?;

    let response = app
        .get(stats_url("top-customers", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_count_at("statistics", 1)
        .assert_json_path("statistics.0.id", customer.id)
        .assert_json_path("statistics.0.email", &customer.email)
        .assert_json_path(
            "statistics.0.full_name",
            format!("{} {}", customer.first_name, customer.last_name),
        )
        .assert_json_path("statistics.0.orders", 1)
        .assert_json_path("statistics.0.formatted_total", core.format_base_price(Some(100.0)));

    assert_price(100.0, number(&response, "/statistics/0/total"), None);
    Ok(())
}

// Bagisto Logo

#[laravel::test]
async fn should_preload_and_show_the_bagisto_logo_through_the_image_cache_route_the_store_configures(
    app: Application,
) -> laravel::Result<()> {
    app::image_cache::configure("imagecache.route", json!("img/cache"));

    let admin = login_as_admin().await?;

    let logo_url = laravel::url::to("img/cache/logo/bagisto.png");

    let response = app
        .get(route("admin.dashboard.index"))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_see_html(&format!("href=\"{logo_url}\""))
        .assert_dont_see_html(&laravel::url::to("cache/logo/bagisto.png"));
    // The account menu shows it from the URL the panel shares.
    assert_eq!(
        crate::support::page_props(&response)["panel"]["ui"]["bagisto_logo_url"],
        json!(logo_url)
    );
    Ok(())
}

#[laravel::test]
async fn should_leave_the_bagisto_logo_out_of_the_admin_panel_when_the_image_cache_route_is_off(
    app: Application,
) -> laravel::Result<()> {
    app::image_cache::configure("imagecache.route", json!(null));

    let admin = login_as_admin().await?;

    app.get(route("admin.dashboard.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_dont_see_html("logo/bagisto.png");
    Ok(())
}
