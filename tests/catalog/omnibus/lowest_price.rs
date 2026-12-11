//! Port of `packages/Webkul/Omnibus/tests/Feature/LowestPriceTest.php`.

use app::models::omnibus::OmnibusPrice;
use app::models::product::Product;
use app::omnibus::OmnibusPriceManager;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::json;

use super::{create_snapshot, set_omnibus_enabled};
use crate::support::product::{create_configurable_product, create_grouped_product, create_simple_product};

/// `beforeEach`: the manager, Omnibus enabled, no snapshot, and the clock stopped at
/// 2026-04-16 12:00:00.
async fn set_up(app: &Application) -> laravel::Result<(OmnibusPriceManager, Timestamp)> {
    set_omnibus_enabled(true).await?;

    OmnibusPrice::query().delete().await?;

    let now: Timestamp = "2026-04-16T12:00:00Z".parse()?;
    app.travel_to(now);

    Ok((OmnibusPriceManager, now))
}

// Lowest Price

#[laravel::test]
async fn should_return_the_lowest_snapshot_price_within_the_lookback_window(app: Application) -> laravel::Result<()> {
    let (manager, now) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 100.00, now.minus(10.days())).await?;

    create_snapshot(product.id, 150.00, now.minus(5.days())).await?;

    assert_eq!(manager.get_lowest_price(&product).await?, Some(100.0));

    Ok(())
}

/// A price saved a moment before the storefront asks, within the same second.
#[laravel::test]
async fn should_count_a_snapshot_recorded_earlier_in_the_current_second(app: Application) -> laravel::Result<()> {
    let (manager, now) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 300.00, now.minus(10.days())).await?;

    create_snapshot(product.id, 250.00, now).await?;

    assert_eq!(manager.get_lowest_price(&product).await?, Some(250.0));

    Ok(())
}

#[laravel::test]
async fn should_ignore_snapshots_older_than_the_configured_lookback_window(app: Application) -> laravel::Result<()> {
    let (manager, now) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 50.00, now.minus(40.days())).await?;

    create_snapshot(product.id, 100.00, now.minus(10.days())).await?;

    assert_eq!(manager.get_lowest_price(&product).await?, Some(100.0));

    Ok(())
}

#[laravel::test]
async fn should_aggregate_the_lowest_price_across_configurable_variants(app: Application) -> laravel::Result<()> {
    let (manager, now) = set_up(&app).await?;
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    let variants = Product::query()
        .filter(Product::parent_id.eq(configurable.id))
        .get()
        .await?;
    for (index, variant) in variants.iter().enumerate() {
        let price = if index == 0 { 45.00 } else { 90.00 };
        create_snapshot(variant.id, price, now.minus(10.days())).await?;
    }

    assert_eq!(manager.get_lowest_price(&configurable).await?, Some(45.0));

    Ok(())
}

#[laravel::test]
async fn should_return_null_when_omnibus_is_disabled(app: Application) -> laravel::Result<()> {
    let (manager, _) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    set_omnibus_enabled(false).await?;

    assert_eq!(manager.get_lowest_price(&product).await?, None);

    Ok(())
}

// Formatted Lowest Price

#[laravel::test]
async fn should_format_the_lowest_price_as_a_currency_string(app: Application) -> laravel::Result<()> {
    let (manager, now) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 99.00, now.minus(10.days())).await?;

    let formatted = manager.get_lowest_price_formatted(&product).await?;

    let formatted = formatted.expect("the lowest price is formatted as a string");
    assert!(formatted.contains("99"), "{formatted}");

    Ok(())
}

#[laravel::test]
async fn should_return_a_null_formatted_price_when_omnibus_is_disabled(app: Application) -> laravel::Result<()> {
    let (manager, _) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    set_omnibus_enabled(false).await?;

    assert_eq!(manager.get_lowest_price_formatted(&product).await?, None);

    Ok(())
}

// Omnibus Price Html

#[laravel::test]
async fn should_return_an_empty_string_when_omnibus_is_disabled(app: Application) -> laravel::Result<()> {
    let (manager, _) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    set_omnibus_enabled(false).await?;

    assert_eq!(manager.get_omnibus_price_html(&product).await?, "");

    Ok(())
}

#[laravel::test]
async fn should_return_an_empty_string_when_the_product_has_no_active_discount(
    app: Application,
) -> laravel::Result<()> {
    let (manager, _) = set_up(&app).await?;
    let product = create_simple_product(json!({})).await?;

    assert_eq!(manager.get_omnibus_price_html(&product).await?, "");

    Ok(())
}

#[laravel::test]
async fn should_return_an_empty_string_for_a_grouped_product_with_no_discounted_associated_items(
    app: Application,
) -> laravel::Result<()> {
    let (manager, _) = set_up(&app).await?;
    let grouped = create_grouped_product(&[100.0, 200.0]).await?;

    assert_eq!(manager.get_omnibus_price_html(&grouped).await?, "");

    Ok(())
}
