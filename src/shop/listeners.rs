//! Port of `packages/Webkul/Shop/src/Listeners/CatalogCache.php`, wired to the events
//! `Webkul\Shop\Providers\EventServiceProvider` lists it for: every change that can alter a cached
//! catalog listing invalidates the catalog API cache.

use laravel::event::{Event, listener};

use super::catalog_api_cache::CatalogApiCache;
use crate::events::{
    CatalogRulePricesReindexed, CategoryCreated, CategoryDeleting, CategoryUpdated, OrderCanceled, OrderSaved,
    ProductCreated, ProductDeleting, ProductPricesReindexed, ProductUpdated, RefundSaved, ReviewDeleting,
    ReviewUpdated,
};

/// `CatalogCache::flush`: every cached catalog API response is invalidated.
async fn flush() -> laravel::Result<()> {
    CatalogApiCache::default().flush().await
}

/// `catalog.product.create.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_product_created(_: Event<ProductCreated>) -> laravel::Result<()> {
    flush().await
}

/// `catalog.product.update.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_product_updated(_: Event<ProductUpdated>) -> laravel::Result<()> {
    flush().await
}

/// `catalog.product.delete.before` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_product_deleting(_: Event<ProductDeleting>) -> laravel::Result<()> {
    flush().await
}

/// `catalog.category.create.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_category_created(_: Event<CategoryCreated>) -> laravel::Result<()> {
    flush().await
}

/// `catalog.category.update.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_category_updated(_: Event<CategoryUpdated>) -> laravel::Result<()> {
    flush().await
}

/// `catalog.category.delete.before` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_category_deleting(_: Event<CategoryDeleting>) -> laravel::Result<()> {
    flush().await
}

/// `catalog.product.price.reindex.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_product_prices_reindexed(_: Event<ProductPricesReindexed>) -> laravel::Result<()> {
    flush().await
}

/// `promotions.catalog_rule.reindex.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_catalog_rule_prices_reindexed(
    _: Event<CatalogRulePricesReindexed>,
) -> laravel::Result<()> {
    flush().await
}

/// `customer.review.update.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_review_updated(_: Event<ReviewUpdated>) -> laravel::Result<()> {
    flush().await
}

/// `customer.review.delete.before` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_review_deleting(_: Event<ReviewDeleting>) -> laravel::Result<()> {
    flush().await
}

/// `checkout.order.save.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_order_saved(_: Event<OrderSaved>) -> laravel::Result<()> {
    flush().await
}

/// `sales.order.cancel.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_order_canceled(_: Event<OrderCanceled>) -> laravel::Result<()> {
    flush().await
}

/// `sales.refund.save.after` → `CatalogCache::flush`.
#[listener]
pub async fn flush_catalog_on_refund_saved(_: Event<RefundSaved>) -> laravel::Result<()> {
    flush().await
}
