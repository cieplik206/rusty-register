//! Port of `packages/Webkul/Admin/tests/Feature/Reporting/ProductReportTest.php`.

use app::models::core::Channel;
use app::models::customer::{Customer, Wishlist};
use app::models::marketing::SearchTerm;
use app::models::product::ProductReview;
use app::support::core;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

use super::{assert_download, number, route_query};
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::create_simple_product;
use crate::support::{admin_session, assert_price, assert_see_text, login_as_admin, route};

/// `route('admin.reporting.products.stats', ['type' => $type, 'channel' => $channel])`.
fn stats_url(r#type: &str, channel: &str) -> String {
    route_query(
        "admin.reporting.products.stats",
        &[("type", r#type), ("channel", channel)],
    )
}

// Index

#[laravel::test]
async fn should_return_the_product_reporting_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.reporting.products.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    for key in [
        "admin::app.reporting.products.index.title",
        "admin::app.reporting.products.index.last-search-terms",
        "admin::app.reporting.products.index.products-with-most-reviews",
        "admin::app.reporting.products.index.top-selling-products-by-quantity",
        "admin::app.reporting.products.index.top-selling-products-by-revenue",
        "admin::app.reporting.products.index.top-search-terms",
    ] {
        assert_see_text(&response, &trans(key, &[]));
    }
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_product_reporting_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.reporting.products.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Stats

#[laravel::test]
async fn should_return_total_sold_quantities_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![OrderItemEntry::with(Some(product), json!({ "qty_ordered": 3 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    app.get(stats_url("total-sold-quantities", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("statistics.quantities.previous", 0)
        .assert_json_path("statistics.quantities.current", 3)
        .assert_json_path("statistics.quantities.progress", 100);
    Ok(())
}

#[laravel::test]
async fn should_return_total_products_added_to_wishlist_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    create!(Wishlist::factory() {
        product_id: product.id,
        customer_id: customer.id,
        channel_id: channel.id,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(stats_url("total-products-added-to-wishlist", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("statistics.wishlist.previous", 0)
        .assert_json_path("statistics.wishlist.current", 1)
        .assert_json_path("statistics.wishlist.progress", 100);
    Ok(())
}

#[laravel::test]
async fn should_return_top_selling_products_by_revenue_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let expensive = create_simple_product(json!({})).await?;

    let cheap = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![
            OrderItemEntry::with(Some(expensive.clone()), json!({ "price": 300 })),
            OrderItemEntry::with(Some(cheap.clone()), json!({ "price": 100, "qty_ordered": 2 })),
        ],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let core = core::load().await?;

    let response = app
        .get(stats_url("top-selling-products-by-revenue", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.id", expensive.id)
        .assert_json_path("statistics.0.formatted_revenue", core.format_base_price(Some(300.0)))
        .assert_json_path("statistics.1.id", cheap.id)
        .assert_json_path("statistics.1.formatted_revenue", core.format_base_price(Some(200.0)));

    assert_price(300.0, number(&response, "statistics.0.revenue"), None);
    assert_price(60.0, number(&response, "statistics.0.progress"), None);
    Ok(())
}

#[laravel::test]
async fn should_return_top_selling_products_by_quantity_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let popular = create_simple_product(json!({})).await?;

    let other = create_simple_product(json!({})).await?;

    let order = create_order(
        json!({ "channel_id": channel.id }),
        vec![
            OrderItemEntry::with(Some(popular.clone()), json!({ "qty_ordered": 5 })),
            OrderItemEntry::with(Some(other.clone()), json!({ "qty_ordered": 1 })),
        ],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(stats_url("top-selling-products-by-quantity", &channel.code))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.id", popular.id)
        .assert_json_path("statistics.1.id", other.id);

    assert_eq!(number(&response, "statistics.0.total_qty_ordered"), 5.0);
    assert_eq!(number(&response, "statistics.1.total_qty_ordered"), 1.0);
    Ok(())
}

#[laravel::test]
async fn should_return_products_with_most_reviews_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    product.channels().attach([channel.id]).await?;

    let customer = Customer::factory().create().await?;

    let (customer_id, customer_name, product_id) = (
        customer.id as i32,
        format!("{} {}", customer.first_name, customer.last_name),
        product.id,
    );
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

    app.get(stats_url("products-with-most-reviews", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 1)
        .assert_json_path("statistics.0.product_id", product.id)
        .assert_json_path("statistics.0.product_name", product.attribute_value("name").await?)
        .assert_json_path("statistics.0.reviews", 2);
    Ok(())
}

#[laravel::test]
async fn should_return_last_search_terms_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let older = create!(SearchTerm::factory() {
        channel_id: channel.id,
        updated_at: laravel::now().minus(1.day()).timestamp(),
    })
    .await?;

    let latest = create!(SearchTerm::factory() { channel_id: channel.id }).await?;

    let admin = login_as_admin().await?;

    app.get(stats_url("last-search-terms", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.id", latest.id)
        .assert_json_path("statistics.0.term", &latest.term)
        .assert_json_path("statistics.1.id", older.id);
    Ok(())
}

#[laravel::test]
async fn should_return_top_search_terms_stats(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let popular = create!(SearchTerm::factory() {
        channel_id: channel.id,
        uses: 5,
    })
    .await?;

    let rare = create!(SearchTerm::factory() {
        channel_id: channel.id,
        uses: 1,
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(stats_url("top-search-terms", &channel.code))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_count_at("statistics", 2)
        .assert_json_path("statistics.0.id", popular.id)
        .assert_json_path("statistics.0.uses", 5)
        .assert_json_path("statistics.1.id", rare.id);
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_product_report_view_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_query(
        "admin.reporting.products.view",
        &[("type", "total-sold-quantities")],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok();
    Ok(())
}

// Export

#[laravel::test]
async fn should_export_the_product_stats(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route_query(
            "admin.reporting.products.export",
            &[("type", "total-sold-quantities"), ("period", "day"), ("format", "csv")],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_download(&response);
    Ok(())
}
