//! Port of `packages/Webkul/Product/tests/Unit/Indexers/PriceIndexerTest.php`.

use app::models::attribute::Attribute;
use app::models::customer::CustomerGroup;
use app::models::product::{Product, ProductAttributeValue, ProductPriceIndex};
use app::product::events::ProductPricesReindexed;
use app::product::indexers::PriceIndexer;
use app::support::php;
use laravel::container::Inject;
use laravel::event::Event;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

use super::super::{associated_product_ids, first_bundle_option_product_ids, variants_of};
use crate::support::assert_price;
use crate::support::product::{
    create_configurable_product, create_product_of_type, create_simple_product, decimal, default_channel,
    set_product_stock,
};

/// The ids the last `catalog.product.price.reindex.after` announced, the `$announced` of the PHP
/// test, as a service its listener injects.
#[derive(Debug, Default)]
struct Announced(std::sync::Mutex<Vec<u32>>);

/// An application recording what `catalog.product.price.reindex.after` announces.
fn app_recording_announced_ids() -> Application {
    app::testing::configure()
        .with_services(|app| {
            app.instance(Announced::default());
        })
        .with_events(|events, _| {
            events.listen_at_dispatch(
                async |event: Event<ProductPricesReindexed>, announced: Inject<Announced>| {
                    *announced.0.lock().unwrap_or_else(|error| error.into_inner()) =
                        event.product_ids.clone().unwrap_or_default();
                },
            );
        })
        .create()
}

/// `compositeProductWithChild($type)`: a composite product of the type and one of the products
/// its price is built from.
async fn composite_product_with_child(r#type: &str) -> laravel::Result<(Product, Product)> {
    let parent = create_product_of_type(r#type).await?;

    let child_id = match r#type {
        "configurable" => variants_of(&parent).await?[0].id,
        "grouped" => associated_product_ids(&parent).await?[0],
        "bundle" => first_bundle_option_product_ids(&parent).await?[0],
        other => return Err(laravel::Error::msg(format!("{other} is not a composite type"))),
    };

    Ok((parent, Product::query().find_or_fail(child_id).await?))
}

/// The id of the attribute of the code.
async fn attribute_id(code: &str) -> laravel::Result<u32> {
    Ok(Attribute::query()
        .filter(Attribute::code.eq(code))
        .first()
        .await?
        .expect("the attribute is seeded")
        .id)
}

/// `startSpecialPriceToday($product, $specialPrice)`: a special price starting today, without
/// reindexing the product.
async fn start_special_price_today(product: &Product, special_price: f64) -> laravel::Result<()> {
    let special_price_id = attribute_id("special_price").await?;
    let special_price_from_id = attribute_id("special_price_from").await?;

    update!(ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(special_price_id))
        { float_value: decimal(special_price) })
    .await?;

    update!(ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(special_price_from_id))
        { date_value: php::now().date() })
    .await?;

    Ok(())
}

/// `indexedMinPriceOf($product)`: the indexed minimum price of the product for guests on the
/// default channel.
async fn indexed_min_price_of(product: &Product) -> laravel::Result<f64> {
    let guest_group_id = CustomerGroup::query()
        .filter(CustomerGroup::code.eq("guest"))
        .first()
        .await?
        .expect("the guest group is seeded")
        .id;

    Ok(ProductPriceIndex::query()
        .filter(ProductPriceIndex::product_id.eq(product.id))
        .filter(ProductPriceIndex::customer_group_id.eq(guest_group_id))
        .filter(ProductPriceIndex::channel_id.eq(default_channel().await?.id))
        .first()
        .await?
        .and_then(|index| index.min_price.to_f64())
        .unwrap_or_default())
}

// Reindexing Given Products

#[laravel::test]
async fn should_reindex_every_set_of_products_handed_to_the_same_indexer(_app: Application) -> laravel::Result<()> {
    let first = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let second = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    start_special_price_today(&first, 60.0).await?;

    start_special_price_today(&second, 70.0).await?;

    let indexer = PriceIndexer;

    indexer.reindex_products(&[first.id]).await?;

    indexer.reindex_products(&[second.id]).await?;

    assert_price(60.0, indexed_min_price_of(&first).await?, None);
    assert_price(70.0, indexed_min_price_of(&second).await?, None);

    Ok(())
}

// Selective Reindexing

/// `it('should reindex the composite parent of a product whose special price starts today')`.
async fn assert_composite_parent_reindexed(app: &Application, r#type: &str) -> laravel::Result<()> {
    let (parent, child) = composite_product_with_child(r#type).await?;

    start_special_price_today(&child, 60.0).await?;

    PriceIndexer.reindex_selective().await?;

    let announced = app.resolve::<Announced>().await;
    let announced = announced.0.lock().unwrap_or_else(|error| error.into_inner()).clone();

    assert_price(60.0, indexed_min_price_of(&child).await?, None);
    assert_price(60.0, indexed_min_price_of(&parent).await?, None);
    assert!(announced.contains(&child.id), "{announced:?}");
    assert!(announced.contains(&parent.id), "{announced:?}");

    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = app_recording_announced_ids)]
async fn should_reindex_the_composite_parent_of_a_product_whose_special_price_starts_today__configurable(
    app: Application,
) -> laravel::Result<()> {
    assert_composite_parent_reindexed(&app, "configurable").await
}

#[allow(non_snake_case)]
#[laravel::test(app = app_recording_announced_ids)]
async fn should_reindex_the_composite_parent_of_a_product_whose_special_price_starts_today__grouped(
    app: Application,
) -> laravel::Result<()> {
    assert_composite_parent_reindexed(&app, "grouped").await
}

#[allow(non_snake_case)]
#[laravel::test(app = app_recording_announced_ids)]
async fn should_reindex_the_composite_parent_of_a_product_whose_special_price_starts_today__bundle(
    app: Application,
) -> laravel::Result<()> {
    assert_composite_parent_reindexed(&app, "bundle").await
}

/// A sold out product keeps its variants' price: a price of nothing would read as a free product.
#[laravel::test]
async fn should_keep_the_price_of_a_configurable_product_with_every_variant_sold_out(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_configurable_product(&[120.0, 90.0]).await?;
    let variants = variants_of(&product).await?;
    set_product_stock(&variants[1], 0).await?;
    PriceIndexer.reindex_rows(std::slice::from_ref(&product)).await?;
    let left = indexed_min_price_of(&variants[0]).await?;
    assert_price(left, indexed_min_price_of(&product).await?, None);

    set_product_stock(&variants[0], 0).await?;
    PriceIndexer.reindex_rows(std::slice::from_ref(&product)).await?;
    assert_price(90.0, indexed_min_price_of(&product).await?, None);
    Ok(())
}
