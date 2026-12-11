//! Port of `packages/Webkul/CatalogRule/src/Listeners`: `CatalogRule.php` and `Product.php`.

use laravel::db::{self, col};
use laravel::event::{Event, listener};

use super::events::CatalogRuleUpdating;
use super::jobs::{DeleteCatalogRuleIndex, UpdateCreateCatalogRuleIndex, UpdateCreateProductIndex, rule_product_ids};
use crate::events::{CatalogRuleDeleting, CatalogRuleUpdated, ProductUpdated};

/// Port of `Webkul\CatalogRule\Listeners\CatalogRule::afterUpdateCreate`: queues the reindex of
/// the rule's catalog rule prices.
#[listener]
pub async fn after_update_create(event: Event<CatalogRuleUpdated>) -> laravel::Result<()> {
    UpdateCreateCatalogRuleIndex {
        catalog_rule: event.catalog_rule.clone(),
    }
    .handle()
    .await
}

/// Port of `Webkul\CatalogRule\Listeners\CatalogRule::beforeUpdate`: drops the rule's prices and
/// queues the reindex of the products it priced.
#[listener]
pub async fn before_update(event: Event<CatalogRuleUpdating>) -> laravel::Result<()> {
    drop_rule_prices(event.catalog_rule_id).await
}

/// Port of `Webkul\CatalogRule\Listeners\CatalogRule::beforeDelete`: drops the rule's prices and
/// queues the reindex of the products it priced.
#[listener]
pub async fn before_delete(event: Event<CatalogRuleDeleting>) -> laravel::Result<()> {
    drop_rule_prices(event.catalog_rule_id).await
}

/// What `beforeUpdate` and `beforeDelete` share.
async fn drop_rule_prices(catalog_rule_id: u32) -> laravel::Result<()> {
    let product_ids = rule_product_ids(catalog_rule_id).await?;

    db::table("catalog_rule_product_prices")
        .filter(col("catalog_rule_id").eq(catalog_rule_id))
        .delete()
        .await?;

    DeleteCatalogRuleIndex { product_ids }.handle().await
}

/// Port of `Webkul\CatalogRule\Listeners\Product::afterUpdate`: queues the reindex of the updated
/// product's catalog rule products and prices.
#[listener]
pub async fn after_product_update(event: Event<ProductUpdated>) -> laravel::Result<()> {
    UpdateCreateProductIndex {
        product: event.product.clone(),
    }
    .handle()
    .await
}
