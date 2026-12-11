//! Port of `packages/Webkul/Product/tests/Unit/ProductRepositoryTest.php`.

use app::product::repository;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{associated_product_ids, first_bundle_option_product_ids, variants_of};
use crate::support::product::{
    create_bundle_product, create_configurable_product, create_grouped_product, create_simple_product,
};

// Composite Parents

#[laravel::test]
async fn should_return_the_configurable_parent_of_its_variants_once(_app: Application) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    let variant_ids: Vec<u32> = variants_of(&configurable)
        .await?
        .iter()
        .map(|variant| variant.id)
        .collect();
    let parent_ids = repository::composite_parent_ids(&variant_ids).await?;

    assert_eq!(parent_ids, vec![configurable.id]);

    Ok(())
}

#[laravel::test]
async fn should_return_the_grouped_parent_of_its_associated_products_once(_app: Application) -> laravel::Result<()> {
    let grouped = create_grouped_product(&[100.0, 200.0]).await?;

    let parent_ids = repository::composite_parent_ids(&associated_product_ids(&grouped).await?).await?;

    assert_eq!(parent_ids, vec![grouped.id]);

    Ok(())
}

#[laravel::test]
async fn should_return_the_bundle_parent_of_its_option_products_once(_app: Application) -> laravel::Result<()> {
    let bundle = create_bundle_product(&[100.0, 200.0]).await?;

    let option_product_ids = first_bundle_option_product_ids(&bundle).await?;

    assert_eq!(
        repository::composite_parent_ids(&option_product_ids).await?,
        vec![bundle.id]
    );

    Ok(())
}

#[laravel::test]
async fn should_return_every_composite_parent_built_from_a_mixed_set_of_products(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0]).await?;

    let grouped = create_grouped_product(&[100.0]).await?;

    let bundle = create_bundle_product(&[100.0]).await?;

    let mut parent_ids = repository::composite_parent_ids(&[
        variants_of(&configurable).await?[0].id,
        associated_product_ids(&grouped).await?[0],
        first_bundle_option_product_ids(&bundle).await?[0],
    ])
    .await?;

    let mut expected = vec![configurable.id, grouped.id, bundle.id];
    parent_ids.sort_unstable();
    expected.sort_unstable();
    assert_eq!(parent_ids, expected);

    Ok(())
}

#[laravel::test]
async fn should_return_nothing_for_products_no_composite_product_is_built_from(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    assert_eq!(
        repository::composite_parent_ids(&[product.id]).await?,
        Vec::<u32>::new()
    );

    Ok(())
}

#[laravel::test]
async fn should_return_nothing_for_no_products(_app: Application) -> laravel::Result<()> {
    assert_eq!(repository::composite_parent_ids(&[]).await?, Vec::<u32>::new());

    Ok(())
}
