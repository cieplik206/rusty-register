//! Port of `packages/Webkul/CatalogRule/src/Jobs`: reindexing the prices a catalog rule touches.

use laravel::db::{self, col};

use super::events::{CatalogRulePricesReindexed, CatalogRulePricesReindexing};
use super::index;
use crate::models::catalog_rule::CatalogRule;
use crate::models::product::Product;
use crate::product::indexers::PriceIndexer;
use crate::product::repository;

/// Port of `Webkul\CatalogRule\Jobs\UpdateCreateCatalogRuleIndex`.
pub struct UpdateCreateCatalogRuleIndex {
    pub catalog_rule: CatalogRule,
}

impl UpdateCreateCatalogRuleIndex {
    /// Port of `UpdateCreateCatalogRuleIndex::handle`: reindexes an active rule (or cleans the
    /// indices of an inactive one), then reindexes the prices of its products and their composite
    /// parents between `promotions.catalog_rule.reindex.before` and `.after`.
    pub async fn handle(&self) -> laravel::Result<()> {
        // `SerializesModels`: the job reads the rule as stored when it runs.
        let catalog_rule = CatalogRule::find(self.catalog_rule.id)
            .await?
            .unwrap_or_else(|| self.catalog_rule.clone());

        let product_ids = if catalog_rule.status {
            index::reindex_rule(&catalog_rule).await?;

            rule_product_ids(catalog_rule.id).await?
        } else {
            let product_ids = rule_product_ids(catalog_rule.id).await?;

            index::clean_product_indices(&product_ids).await?;

            product_ids
        };

        reindex_prices(product_ids).await
    }
}

/// Port of `Webkul\CatalogRule\Jobs\DeleteCatalogRuleIndex`.
pub struct DeleteCatalogRuleIndex {
    pub product_ids: Vec<u32>,
}

impl DeleteCatalogRuleIndex {
    /// Port of `DeleteCatalogRuleIndex::handle`: reindexes the prices of the products and their
    /// composite parents between `promotions.catalog_rule.reindex.before` and `.after`.
    pub async fn handle(&self) -> laravel::Result<()> {
        reindex_prices(self.product_ids.clone()).await
    }
}

/// Port of `Webkul\CatalogRule\Jobs\UpdateCreateProductIndex`: reindexes the catalog rule
/// products and prices of an updated product.
pub struct UpdateCreateProductIndex {
    pub product: Product,
}

impl UpdateCreateProductIndex {
    /// Port of `UpdateCreateProductIndex::handle`.
    pub async fn handle(&self) -> laravel::Result<()> {
        index::reindex_product(&self.product).await
    }
}

/// `$catalogRule->catalog_rule_products->pluck('product_id')->unique()`.
pub async fn rule_product_ids(catalog_rule_id: u32) -> laravel::Result<Vec<u32>> {
    let product_ids: Vec<u32> = db::table("catalog_rule_products")
        .filter(col("catalog_rule_id").eq(catalog_rule_id))
        .order_by("id")
        .pluck("product_id")
        .await?;

    Ok(unique(product_ids))
}

/// The products with their composite parents, their prices reindexed between
/// `promotions.catalog_rule.reindex.before` and `.after`.
async fn reindex_prices(product_ids: Vec<u32>) -> laravel::Result<()> {
    let parent_ids = repository::composite_parent_ids(&product_ids).await?;
    let product_ids = unique(product_ids.into_iter().chain(parent_ids).collect());

    CatalogRulePricesReindexing {
        product_ids: Some(product_ids.clone()),
    }
    .dispatch()
    .await?;

    PriceIndexer.reindex_products(&product_ids).await?;

    CatalogRulePricesReindexed {
        product_ids: Some(product_ids.clone()),
    }
    .dispatch()
    .await?;
    crate::events::CatalogRulePricesReindexed { product_ids }
        .dispatch()
        .await?;

    Ok(())
}

/// The ids, each once, in the order first seen.
fn unique(ids: Vec<u32>) -> Vec<u32> {
    let mut unique = Vec::with_capacity(ids.len());

    for id in ids {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }

    unique
}
