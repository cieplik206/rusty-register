//! Port of `Webkul\Product\Services\Search\Indexers\ElasticSearchIndexer` and `NullIndexer`, and
//! of `SearchEngineManager::indexer()`: what keeps the search engine's index in step with the
//! catalog.

use super::{SearchEngine, format_index_name};
use crate::models::product::Product;
use crate::product::indexers::ElasticSearchIndexer as ElasticSearchHelper;
use crate::support::core;

/// The search indexer of the configured engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchIndexer {
    /// `NullIndexer`: no external search engine is configured, so there is nothing to index.
    Null,
    /// `ElasticSearchIndexer`.
    Elastic,
}

impl SearchIndexer {
    /// Port of `SearchEngineManager::indexer`: the indexer of the master engine, the null one
    /// unless an external engine is enabled.
    pub async fn resolve() -> laravel::Result<Self> {
        Ok(match SearchEngine::master().await? {
            SearchEngine::Database => SearchIndexer::Null,
            SearchEngine::Elastic => SearchIndexer::Elastic,
        })
    }

    /// `indexBatch($products)`: (re)indexes the products.
    pub async fn index_batch(self, products: &[Product]) -> laravel::Result<()> {
        match self {
            SearchIndexer::Null => Ok(()),
            SearchIndexer::Elastic => ElasticSearchHelper::new().reindex_rows(products).await,
        }
    }

    /// `deleteBatch($productIds)`: removes the products from every channel and locale index.
    pub async fn delete_batch(self, product_ids: &[u32]) -> laravel::Result<()> {
        if self == SearchIndexer::Null {
            return Ok(());
        }

        let core = core::load().await?;
        let mut remove_indices = Vec::new();

        for channel in core.all_channels() {
            for locale in core.channel_locales(channel) {
                let index = format_index_name(&channel.code, &locale.code).await?;

                if !remove_indices.iter().any(|(name, _)| *name == index) {
                    remove_indices.push((index, product_ids.to_vec()));
                }
            }
        }

        ElasticSearchHelper::new().delete_indices(&remove_indices).await
    }

    /// `reindexFull()`: reindexes every product.
    pub async fn reindex_full(self) -> laravel::Result<()> {
        match self {
            SearchIndexer::Null => Ok(()),
            SearchIndexer::Elastic => ElasticSearchHelper::new().reindex_full().await,
        }
    }
}
