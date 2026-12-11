//! Port of `packages/Webkul/Product/tests/Unit/Indexers/FlatIndexerTest.php`.
//!
//! The last PHP test leaves a pagination cursor in the request before a full reindex. The Rust
//! indexer reads no request, so there is no cursor to leave: the test runs the full reindex after
//! dropping the product's flat rows.

use app::models::attribute::Attribute;
use app::models::core::{Channel, Locale};
use app::models::product::{Product, ProductAttributeValue, ProductFlat};
use app::product::indexers::FlatIndexer;
use app::support::core;
use app::support::translator;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::{create_simple_product, default_channel, fresh};
use crate::support::{assert_price, fake};

/// `beforeEach`: a channel whose only locale is a new one, not the admin locale.
async fn set_up() -> laravel::Result<(Locale, Channel)> {
    let default_channel = default_channel().await?;

    let channel_locale = Locale::factory().create().await?;

    let channel = create!(Channel::factory() {
        root_category_id: default_channel.root_category_id,
        default_locale_id: channel_locale.id,
        base_currency_id: default_channel.base_currency_id,
    })
    .await?;

    channel.locales().sync([channel_locale.id]).await?;

    core::refresh().await?;

    Ok((channel_locale, channel))
}

/// `nameProductIn($product, $localeCode, $name)`: the product's name in the locale, without
/// reindexing it.
async fn name_product_in(product: &Product, locale_code: &str, name: &str) -> laravel::Result<()> {
    let attribute_id = Attribute::query()
        .filter(Attribute::code.eq("name"))
        .first()
        .await?
        .expect("the name attribute is seeded")
        .id;

    create!(ProductAttributeValue {
        product_id: product.id,
        attribute_id: attribute_id,
        locale: locale_code,
        text_value: name,
        unique_id: format!("{locale_code}|{}|{attribute_id}", product.id),
    })
    .await?;

    Ok(())
}

/// `reindexFlatOn($product, $channelIds)`: the product put on the channels and its flat rows
/// rewritten.
async fn reindex_flat_on(product: &Product, channel_ids: &[u32]) -> laravel::Result<()> {
    product.channels().sync(channel_ids.to_vec()).await?;

    FlatIndexer.refresh(&fresh(product).await?).await
}

/// `flatRowOn($productId, $channelCode, $localeCode)`.
async fn flat_row_on(product_id: u32, channel_code: &str, locale_code: &str) -> laravel::Result<Option<ProductFlat>> {
    ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product_id))
        .filter(ProductFlat::channel.eq(channel_code))
        .filter(ProductFlat::locale.eq(locale_code))
        .first()
        .await
}

/// `fake()->words(3, true)`.
fn three_words() -> String {
    fake(|fake| fake.words(3))
}

// Channel Without The Admin Locale

#[laravel::test]
async fn should_write_the_flat_row_of_a_channel_in_its_own_locale_from_the_values_saved_in_that_locale(
    _app: Application,
) -> laravel::Result<()> {
    let (channel_locale, channel) = set_up().await?;
    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let name = three_words();
    name_product_in(&product, &channel_locale.code, &name).await?;

    reindex_flat_on(&product, &[default_channel().await?.id, channel.id]).await?;

    let row = flat_row_on(product.id, &channel.code, &channel_locale.code).await?;

    let row = row.expect("the channel has a flat row in its locale");
    assert_eq!(row.name.as_deref(), Some(name.as_str()));
    assert_eq!(row.sku, product.sku);
    assert_price(
        100.0,
        row.price.and_then(|price| price.to_f64()).unwrap_or_default(),
        None,
    );

    Ok(())
}

#[laravel::test]
async fn should_write_the_admin_locale_flat_row_of_a_channel_that_lacks_the_admin_locale_from_the_channel_default_locale(
    _app: Application,
) -> laravel::Result<()> {
    let (channel_locale, channel) = set_up().await?;
    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let name = three_words();
    name_product_in(&product, &channel_locale.code, &name).await?;

    reindex_flat_on(&product, &[channel.id]).await?;

    let row = flat_row_on(product.id, &channel.code, &translator::locale()).await?;

    let row = row.expect("the channel has a flat row in the admin locale");
    assert_eq!(row.name.as_deref(), Some(name.as_str()));
    assert_price(
        100.0,
        row.price.and_then(|price| price.to_f64()).unwrap_or_default(),
        None,
    );

    Ok(())
}

#[laravel::test]
async fn should_keep_the_admin_locale_values_on_a_channel_that_has_the_admin_locale(
    _app: Application,
) -> laravel::Result<()> {
    let (channel_locale, channel) = set_up().await?;
    let admin_name = three_words();
    let product = create_simple_product(json!({
        "name": { "text_value": admin_name, "locale": translator::locale() },
    }))
    .await?;

    name_product_in(&product, &channel_locale.code, &three_words()).await?;

    let default_channel = default_channel().await?;
    reindex_flat_on(&product, &[default_channel.id, channel.id]).await?;

    let row = flat_row_on(product.id, &default_channel.code, &translator::locale()).await?;
    assert_eq!(row.and_then(|row| row.name), Some(admin_name));

    Ok(())
}

#[laravel::test]
async fn should_write_only_the_admin_locale_flat_rows_when_refreshing_the_admin_locale(
    _app: Application,
) -> laravel::Result<()> {
    let (channel_locale, channel) = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    let name = three_words();
    name_product_in(&product, &channel_locale.code, &name).await?;

    product.channels().sync([channel.id]).await?;

    FlatIndexer.refresh_admin_locale(&[fresh(&product).await?]).await?;

    let row = flat_row_on(product.id, &channel.code, &translator::locale()).await?;
    let row = row.expect("the channel has a flat row in the admin locale");
    assert_eq!(row.name.as_deref(), Some(name.as_str()));
    assert!(
        flat_row_on(product.id, &channel.code, &channel_locale.code)
            .await?
            .is_none()
    );

    Ok(())
}

// Batched Reindexing

#[laravel::test]
async fn should_reindex_every_product_in_a_full_flat_reindex_when_an_earlier_batched_reindex_left_its_cursor_in_the_request(
    _app: Application,
) -> laravel::Result<()> {
    let _ = set_up().await?;
    let product = create_simple_product(json!({})).await?;

    ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .delete()
        .await?;

    FlatIndexer.reindex_full().await?;

    let default_channel = default_channel().await?;
    let row = flat_row_on(product.id, &default_channel.code, &translator::locale()).await?;
    let row = row.expect("the product has a flat row again");
    assert_eq!(row.sku, product.sku);

    Ok(())
}
