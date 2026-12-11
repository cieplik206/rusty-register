//! Port of `packages/Webkul/Omnibus/tests/Feature/PriceRecordingTest.php`.

use app::models::core::Currency;
use app::models::omnibus::OmnibusPrice;
use app::models::product::{Product, ProductGroupedProduct};
use app::omnibus::OmnibusPriceManager;
use app::support::core;
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{current_channel, set_omnibus_enabled};
use crate::support::product::{
    create_bundle_product, create_configurable_product, create_grouped_product, create_simple_product,
};

/// `beforeEach`: the manager, Omnibus disabled and no snapshot.
async fn set_up() -> laravel::Result<OmnibusPriceManager> {
    set_omnibus_enabled(false).await?;

    OmnibusPrice::query().delete().await?;

    Ok(OmnibusPriceManager)
}

/// `OmnibusPrice::query()->where('product_id', $productId)->count()`.
async fn snapshot_count(product_id: u32) -> laravel::Result<u64> {
    OmnibusPrice::query()
        .filter(OmnibusPrice::product_id.eq(product_id))
        .count()
        .await
}

/// `OmnibusPrice::query()->whereIn('product_id', $productIds)->count()`.
async fn snapshot_count_of(product_ids: &[u32]) -> laravel::Result<u64> {
    OmnibusPrice::query()
        .filter(OmnibusPrice::product_id.is_in(product_ids.to_vec()))
        .count()
        .await
}

/// `$configurable->variants`.
async fn variants_of(configurable: &Product) -> laravel::Result<Vec<Product>> {
    Product::query()
        .filter(Product::parent_id.eq(configurable.id))
        .get()
        .await
}

/// `Currency::factory()->create()` attached to the current channel:
/// `core()->getCurrentChannel()->currencies()->attach($currency->id)`.
async fn currency_on_current_channel() -> laravel::Result<Currency> {
    let currency = Currency::factory().create().await?;

    db::table("channel_currencies")
        .insert(values! { channel_id: current_channel().await?.id, currency_id: currency.id })
        .await?;
    core::refresh().await?;

    Ok(currency)
}

// Enablement Gate

#[laravel::test]
async fn should_record_no_snapshots_when_omnibus_is_disabled_on_every_channel(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    let count = manager.record_price(&product, None).await?;

    assert_eq!(count, 0);
    assert_eq!(snapshot_count(product.id).await?, 0);

    Ok(())
}

#[laravel::test]
async fn should_record_a_snapshot_when_omnibus_is_enabled_on_the_current_channel(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    set_omnibus_enabled(true).await?;

    let count = manager.record_price(&product, None).await?;

    assert!(count >= 1);
    assert!(snapshot_count(product.id).await? > 0);

    Ok(())
}

// Currencies

#[laravel::test]
async fn should_record_a_snapshot_in_every_currency_of_the_channel(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    let currency = currency_on_current_channel().await?;

    set_omnibus_enabled(true).await?;

    manager.record_price(&product, None).await?;

    let codes: Vec<String> = OmnibusPrice::query()
        .filter(OmnibusPrice::product_id.eq(product.id))
        .get()
        .await?
        .into_iter()
        .map(|snapshot| snapshot.currency_code)
        .collect();
    let base_currency_code = core::load()
        .await?
        .channel_base_currency_of_current()
        .map(|currency| currency.code.clone())
        .expect("the channel has a base currency");
    assert!(codes.contains(&base_currency_code), "{codes:?}");
    assert!(codes.contains(&currency.code), "{codes:?}");

    Ok(())
}

#[laravel::test]
async fn should_keep_the_shopper_on_the_currency_they_browse_in_after_recording_a_price(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    let currency = currency_on_current_channel().await?;

    core::load().await?.set_current_currency(&currency.code);

    set_omnibus_enabled(true).await?;

    manager.record_price(&product, None).await?;

    let current_code = core::load()
        .await?
        .current_currency()
        .map(|currency| currency.code.clone());
    assert_eq!(current_code, Some(currency.code));

    Ok(())
}

// Deduplication

#[laravel::test]
async fn should_not_duplicate_a_snapshot_when_the_price_is_unchanged(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    set_omnibus_enabled(true).await?;

    manager.record_price(&product, None).await?;
    manager.record_price(&product, None).await?;

    assert_eq!(snapshot_count(product.id).await?, 1);

    Ok(())
}

// Composite Types

#[laravel::test]
async fn should_snapshot_every_variant_of_a_configurable_product(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    set_omnibus_enabled(true).await?;
    OmnibusPrice::query().delete().await?;

    manager.record_price(&configurable, None).await?;

    let variant_ids: Vec<u32> = variants_of(&configurable)
        .await?
        .iter()
        .map(|variant| variant.id)
        .collect();

    assert_eq!(snapshot_count_of(&variant_ids).await?, variant_ids.len() as u64);

    Ok(())
}

#[laravel::test]
async fn should_snapshot_the_associated_products_of_a_grouped_product(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let grouped = create_grouped_product(&[100.0, 200.0]).await?;

    set_omnibus_enabled(true).await?;
    OmnibusPrice::query().delete().await?;

    manager.record_price(&grouped, None).await?;

    let associated_ids: Vec<u32> = ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(grouped.id))
        .get()
        .await?
        .iter()
        .map(|link| link.associated_product_id)
        .collect();

    assert!(snapshot_count_of(&associated_ids).await? >= associated_ids.len() as u64);

    Ok(())
}

#[laravel::test]
async fn should_snapshot_a_bundle_product(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let bundle = create_bundle_product(&[100.0, 200.0]).await?;

    set_omnibus_enabled(true).await?;
    OmnibusPrice::query().delete().await?;

    manager.record_price(&bundle, None).await?;

    assert!(snapshot_count(bundle.id).await? > 0);

    Ok(())
}

#[laravel::test]
async fn should_record_each_variant_exactly_once_even_when_walking_from_the_parent(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    set_omnibus_enabled(true).await?;
    OmnibusPrice::query().delete().await?;

    manager.record_price(&configurable, None).await?;

    for variant in variants_of(&configurable).await? {
        assert_eq!(snapshot_count(variant.id).await?, 1);
    }

    Ok(())
}

// Bulk Path

#[laravel::test]
async fn should_record_snapshots_for_a_batch_of_products_in_one_call(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let products = vec![
        create_simple_product(json!({ "price": { "float_value": 100 } })).await?,
        create_simple_product(json!({ "price": { "float_value": 200 } })).await?,
        create_simple_product(json!({ "price": { "float_value": 300 } })).await?,
    ];

    set_omnibus_enabled(true).await?;
    OmnibusPrice::query().delete().await?;

    let count = manager.record_bulk_price(&products, None, None).await?;

    assert!(count >= 3);

    for product in &products {
        assert!(snapshot_count(product.id).await? > 0);
    }

    Ok(())
}

#[laravel::test]
async fn should_invoke_the_progress_callback_once_per_top_level_product_only(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;
    let simple = create_simple_product(json!({})).await?;

    set_omnibus_enabled(true).await?;

    let mut advanced = 0;

    manager
        .record_bulk_price(&[configurable, simple], None, Some(&mut || advanced += 1))
        .await?;

    assert_eq!(advanced, 2);

    Ok(())
}

#[laravel::test]
async fn should_skip_descendants_that_are_already_present_in_the_top_level_batch(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    set_omnibus_enabled(true).await?;
    OmnibusPrice::query().delete().await?;

    let variants = variants_of(&configurable).await?;
    let mut batch = vec![configurable];
    batch.extend(variants.iter().cloned());

    manager.record_bulk_price(&batch, None, None).await?;

    for variant in &variants {
        assert_eq!(snapshot_count(variant.id).await?, 1);
    }

    Ok(())
}
