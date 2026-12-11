//! Port of `packages/Webkul/Omnibus/tests/Feature/DescendantResolutionTest.php`.

use app::models::product::{Product, ProductGroupedProduct};
use app::omnibus::{OmnibusPriceProvider, resolve_provider};
use laravel::testing::prelude::*;

use crate::support::product::{
    create_bundle_product, create_configurable_product, create_grouped_product, create_product_of_type,
};

/// `it('should resolve the default provider for leaf product types')`.
async fn assert_resolves_default_provider(r#type: &str) -> laravel::Result<()> {
    let product = create_product_of_type(r#type).await?;

    assert_eq!(resolve_provider(&product), OmnibusPriceProvider::Default);

    Ok(())
}

/// `it('should return no descendants for leaf product types')`.
async fn assert_no_descendants(r#type: &str) -> laravel::Result<()> {
    let product = create_product_of_type(r#type).await?;

    let provider = resolve_provider(&product);

    assert_eq!(provider.descendant_product_ids(&product).await?, Vec::<u32>::new());

    Ok(())
}

/// The ids of the configurable product's variants.
async fn variant_ids(configurable: &Product) -> laravel::Result<Vec<u32>> {
    Ok(Product::query()
        .filter(Product::parent_id.eq(configurable.id))
        .get()
        .await?
        .into_iter()
        .map(|variant| variant.id)
        .collect())
}

// Resolver Mapping

#[allow(non_snake_case)]
#[laravel::test]
async fn should_resolve_the_default_provider_for_leaf_product_types__simple(_app: Application) -> laravel::Result<()> {
    assert_resolves_default_provider("simple").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_resolve_the_default_provider_for_leaf_product_types__virtual(_app: Application) -> laravel::Result<()> {
    assert_resolves_default_provider("virtual").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_resolve_the_default_provider_for_leaf_product_types__downloadable(
    _app: Application,
) -> laravel::Result<()> {
    assert_resolves_default_provider("downloadable").await
}

#[laravel::test]
async fn should_resolve_the_configurable_provider_for_configurable_products(_app: Application) -> laravel::Result<()> {
    let product = create_configurable_product(&[100.0, 200.0]).await?;

    assert_eq!(resolve_provider(&product), OmnibusPriceProvider::Configurable);

    Ok(())
}

#[laravel::test]
async fn should_resolve_the_grouped_provider_for_grouped_products(_app: Application) -> laravel::Result<()> {
    let product = create_grouped_product(&[100.0, 200.0]).await?;

    assert_eq!(resolve_provider(&product), OmnibusPriceProvider::Grouped);

    Ok(())
}

#[laravel::test]
async fn should_resolve_the_bundle_provider_for_bundle_products(_app: Application) -> laravel::Result<()> {
    let product = create_bundle_product(&[100.0, 200.0]).await?;

    assert_eq!(resolve_provider(&product), OmnibusPriceProvider::Bundle);

    Ok(())
}

// Descendant Resolution For Leaf Types

#[allow(non_snake_case)]
#[laravel::test]
async fn should_return_no_descendants_for_leaf_product_types__simple(_app: Application) -> laravel::Result<()> {
    assert_no_descendants("simple").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_return_no_descendants_for_leaf_product_types__virtual(_app: Application) -> laravel::Result<()> {
    assert_no_descendants("virtual").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_return_no_descendants_for_leaf_product_types__downloadable(_app: Application) -> laravel::Result<()> {
    assert_no_descendants("downloadable").await
}

// Descendant Resolution For Composite Types

#[laravel::test]
async fn should_return_every_variant_id_for_a_configurable_product(_app: Application) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    let provider = resolve_provider(&configurable);

    let mut variant_ids = variant_ids(&configurable).await?;
    variant_ids.sort_unstable();
    let mut descendant_ids = provider.descendant_product_ids(&configurable).await?;
    descendant_ids.sort_unstable();

    assert_eq!(descendant_ids, variant_ids);

    Ok(())
}

#[laravel::test]
async fn should_return_every_associated_product_id_for_a_grouped_product(_app: Application) -> laravel::Result<()> {
    let grouped = create_grouped_product(&[100.0, 200.0]).await?;

    let provider = resolve_provider(&grouped);

    let mut associated_ids: Vec<u32> = ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(grouped.id))
        .get()
        .await?
        .into_iter()
        .map(|link| link.associated_product_id)
        .collect();
    associated_ids.sort_unstable();
    let mut descendant_ids = provider.descendant_product_ids(&grouped).await?;
    descendant_ids.sort_unstable();

    assert_eq!(descendant_ids, associated_ids);

    Ok(())
}

#[laravel::test]
async fn should_return_the_option_product_ids_for_a_bundle_product_not_the_parent_id(
    _app: Application,
) -> laravel::Result<()> {
    let bundle = create_bundle_product(&[100.0, 200.0]).await?;

    let provider = resolve_provider(&bundle);

    let descendant_ids = provider.descendant_product_ids(&bundle).await?;

    assert!(!descendant_ids.contains(&bundle.id));
    assert!(!descendant_ids.is_empty());

    for id in descendant_ids {
        assert_ne!(id, bundle.id);
    }

    Ok(())
}
