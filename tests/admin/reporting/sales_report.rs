//! Port of `packages/Webkul/Admin/tests/Feature/Reporting/SalesReportTest.php`.

use app::admin::reporting::cart::CartReporting;
use app::models::checkout::{Cart, CartItem};
use app::models::core::Channel;
use app::models::customer::Customer;
use app::sales::refunds::{self, NewRefund, NewRefundItems};
use app::support::core;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::{Value, json};

use super::{assert_download, number, route_query, sum};
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::{create_simple_product, decimal};
use crate::support::{admin_session, assert_price, assert_see_text, login_as_admin, route};

/// `route('admin.reporting.sales.stats', ['type' => $type, 'channel' => $channel])`.
fn stats_url(r#type: &str, channel: &str) -> String {
    route_query("admin.reporting.sales.stats", &[("type", r#type), ("channel", channel)])
}

/// A product attribute value as the decimal a price or weight column stores, `0` when unset.
fn decimal_of(value: &Value) -> laravel::numeric::Decimal {
    let number = match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        _ => 0.0,
    };

    decimal(number)
}

// Index

#[laravel::test]
async fn should_return_the_sales_reporting_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.reporting.sales.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.reporting.sales.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.reporting.sales.index.refunds", &[]));
    assert_see_text(&response, &trans("admin::app.reporting.sales.index.total-sales", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_sales_reporting_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.reporting.sales.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Stats

#[laravel::test]
async fn should_return_total_sales_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("total-sales", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.sales.previous", 0)
        .assert_json_path("statistics.sales.progress", 100)
        .assert_json_path(
            "statistics.sales.formatted_total",
            core::load().await?.format_base_price(Some(100.0)),
        );

    assert_price(100.0, number(&response, "statistics.sales.current"), None);
    assert_eq!(sum(&response, "statistics.over_time.current", "count"), 1.0);
    assert_price(100.0, sum(&response, "statistics.over_time.current", "total"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_abandoned_carts_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let a_month_ago = laravel::now().minus(1.month()).start_of_day()?;

    let cart = create!(Cart::factory() {
        channel_id: channel.id,
        customer_id: customer.id,
        customer_first_name: customer.first_name.clone(),
        customer_last_name: customer.last_name.clone(),
        customer_email: customer.email.clone(),
        is_guest: false,
        is_active: true,
        created_at: a_month_ago.clone(),
    })
    .await?;

    let price = decimal_of(&product.attribute_value("price").await?);

    create!(CartItem::factory() {
        cart_id: cart.id,
        product_id: product.id,
        sku: product.sku.clone(),
        quantity: 1u32,
        name: product.attribute_value("name").await?.as_str().map(str::to_owned),
        price: price.clone(),
        base_price: price.clone(),
        total: price.clone(),
        base_total: price.clone(),
        weight: decimal_of(&product.attribute_value("weight").await?),
        r#type: product.r#type.clone(),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(route_query(
        "admin.reporting.sales.stats",
        &[
            ("start", &a_month_ago.date().to_string()),
            ("type", "abandoned-carts"),
            ("channel", &channel.code),
        ],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("statistics.carts.current", 1)
    .assert_json_path("statistics.carts.progress", 100)
    .assert_json_count_at("statistics.products", 1)
    .assert_json_path("statistics.products.0.id", product.id)
    .assert_json_path("statistics.products.0.count", 1);
    Ok(())
}

#[laravel::test]
async fn should_keep_the_reporting_window_intact_while_working_out_the_abandoned_cart_figures(
    _app: Application,
) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    create!(Cart::factory() {
        channel_id: channel.id,
        is_active: true,
        created_at: laravel::now().minus(3.days()),
    })
    .await?;

    let reporting = CartReporting::new().await?.set_channel(Some(&channel.code)).await?;

    let end_date = reporting.end_date().clone();

    assert_eq!(
        reporting
            .total_abandoned_cart_rate(reporting.start_date(), reporting.end_date())
            .await?,
        100.0
    );
    assert_eq!(reporting.total_abandoned_cart_rate_progress().await?.current, 100.0);
    assert_eq!(reporting.total_abandoned_carts_progress().await?.current, 1);
    assert_eq!(reporting.end_date(), &end_date);
    Ok(())
}

#[laravel::test]
async fn should_return_total_orders_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;
    create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("total-orders", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.orders.previous", 0)
        .assert_json_path("statistics.orders.current", 2)
        .assert_json_path("statistics.orders.progress", 100);

    assert_eq!(sum(&response, "statistics.over_time.current", "count"), 2.0);
    Ok(())
}

#[laravel::test]
async fn should_return_average_sales_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    for price in [100, 300] {
        let order = create_order(
            json!({ "channel_id": channel.id }),
            vec![OrderItemEntry::with(None, json!({ "price": price }))],
            None,
        )
        .await?;

        invoice_order(&order, vec![], None, None).await?;
    }

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("average-sales", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.sales.progress", 100)
        .assert_json_path(
            "statistics.sales.formatted_total",
            core::load().await?.format_base_price(Some(200.0)),
        );

    assert_price(200.0, number(&response, "statistics.sales.current"), None);
    assert_eq!(sum(&response, "statistics.over_time.current", "count"), 2.0);
    Ok(())
}

#[laravel::test]
async fn should_return_shipping_collected_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let order = create_order(
        json!({
            "channel_id": channel.id,
            "shipping_amount": 10,
            "base_shipping_amount": 10,
        }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("shipping-collected", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.shipping_collected.progress", 100)
        .assert_json_path(
            "statistics.shipping_collected.formatted_total",
            core::load().await?.format_base_price(Some(10.0)),
        )
        .assert_json_count_at("statistics.top_methods", 1)
        .assert_json_path("statistics.top_methods.0.title", &order.shipping_title);

    assert_price(10.0, number(&response, "statistics.shipping_collected.current"), None);
    assert_price(10.0, number(&response, "statistics.top_methods.0.total"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_tax_collected_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(
            None,
            json!({ "tax_amount": 5, "base_tax_amount": 5 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("tax-collected", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.tax_collected.progress", 100)
        .assert_json_path(
            "statistics.tax_collected.formatted_total",
            core::load().await?.format_base_price(Some(5.0)),
        );

    assert_price(5.0, number(&response, "statistics.tax_collected.current"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_refunds_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(None, json!({ "price": 100 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refunds::create(NewRefund {
        order_id: order.id,
        refund: NewRefundItems {
            items: vec![(order.items[0].id, 1)],
            shipping: 0.0,
            adjustment_refund: 0.0,
            adjustment_fee: 0.0,
        },
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("refunds", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("statistics.refunds.progress", 100)
        .assert_json_path(
            "statistics.refunds.formatted_total",
            core::load().await?.format_base_price(Some(100.0)),
        );

    assert_price(100.0, number(&response, "statistics.refunds.current"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_top_payment_methods_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    for payment_method in ["cashondelivery", "cashondelivery", "moneytransfer"] {
        create_order(
            json!({ "channel_id": channel.id, "payment_method": payment_method }),
            vec![OrderItemEntry::default()],
            None,
        )
        .await?;
    }

    let admin = login_as_admin().await?;

    app.get(stats_url("top-payment-methods", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.method", "cashondelivery")
        .assert_json_path("statistics.0.total", 2)
        .assert_json_path("statistics.1.method", "moneytransfer")
        .assert_json_path("statistics.1.total", 1);
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_sales_report_view_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_query("admin.reporting.sales.view", &[("type", "total-sales")]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Export

#[laravel::test]
async fn should_export_the_sales_stats(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route_query(
            "admin.reporting.sales.export",
            &[("type", "total-sales"), ("period", "day"), ("format", "csv")],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_download(&response);
    Ok(())
}
