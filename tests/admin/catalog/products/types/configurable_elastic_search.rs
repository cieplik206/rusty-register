//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types/ConfigurableElasticSearchTest.php`.

use app::events::ProductDeleting;
use app::product::jobs::search::{DeleteProducts, IndexProducts};
use app::product::search::{self, SearchEngine};
use app::support::core;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_configurable_product;
use crate::support::set_config;

/// `useElasticSearchEngine()`: switches the catalog search engine to Elasticsearch for the current
/// request.
async fn use_elastic_search_engine() -> laravel::Result<()> {
    set_config(&[
        (search::ENABLED_KEY, json!("1")),
        (search::ENGINE_KEY, json!(SearchEngine::Elastic.value())),
    ])
    .await?;

    // `CacheGeneration::bump(CoreConfigRepository::class)`: the cached settings are read again.
    core::refresh().await?;

    Ok(())
}

// Deleting A Variant

#[laravel::test]
async fn should_reindex_the_configurable_parent_instead_of_deleting_it_from_the_search_index_when_a_variant_is_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    let variant = configurable.variants.first().expect("the product has variants").clone();

    use_elastic_search_engine().await?;

    let queue = queue::fake();

    ProductDeleting { product_id: variant.id }.dispatch().await?;

    queue.assert_pushed_where::<DeleteProducts>(|job| job.product_ids == vec![variant.id]);

    queue.assert_pushed_where::<IndexProducts>(|job| job.product_ids.contains(&configurable.id));
    Ok(())
}

#[laravel::test]
async fn should_not_include_a_surviving_parent_in_the_search_index_delete_job_when_a_variant_is_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    let variant = configurable.variants.first().expect("the product has variants").clone();

    use_elastic_search_engine().await?;

    let queue = queue::fake();

    ProductDeleting { product_id: variant.id }.dispatch().await?;

    queue.assert_pushed_where::<DeleteProducts>(|job| !job.product_ids.contains(&configurable.id));
    Ok(())
}

// Deleting The Configurable

#[laravel::test]
async fn should_delete_the_parent_and_every_variant_from_the_search_index_when_the_configurable_itself_is_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0, 200.0]).await?;

    let variant_ids: Vec<u32> = configurable.variants.iter().map(|variant| variant.id).collect();

    use_elastic_search_engine().await?;

    let queue = queue::fake();

    ProductDeleting {
        product_id: configurable.id,
    }
    .dispatch()
    .await?;

    queue.assert_pushed_where::<DeleteProducts>(|job| {
        let ids = &job.product_ids;

        ids.contains(&configurable.id) && variant_ids.iter().all(|id| ids.contains(id))
    });

    queue.assert_not_pushed::<IndexProducts>();
    Ok(())
}
