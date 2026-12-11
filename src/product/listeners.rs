//! Port of `packages/Webkul/Product/src/Listeners`: the flat rows and indices that follow the
//! catalog, imports, and the stock an order or refund moves.

use laravel::db::{self, col};
use laravel::event::{Event, listener};
use laravel::queue;

use super::indexers::FlatIndexer;
use super::jobs::search::{DeleteProducts, IndexProducts};
use super::jobs::{UpdateCreateInventoryIndex, UpdateCreatePriceIndex};
use crate::events::{
    AttributeFamilyUpdated, CategoryDeleted, CategoryUpdated, ImportBatchIndexed, InventorySourceDeleted,
    OrderCanceled, OrderSaved, ProductCreated, ProductDeleting, ProductUpdated, RefundSaved,
};
use crate::models::product::{Product, ProductBundleOption, ProductBundleOptionProduct, ProductGroupedProduct};
use crate::models::sales::{Order, OrderItem, RefundItem};

/// Port of `Webkul\Product\Listeners\Product::afterCreate`: writes the product's flat rows and
/// queues the indexing of it and its relatives in the search engine.
#[listener]
pub async fn after_create(event: Event<ProductCreated>) -> laravel::Result<()> {
    FlatIndexer.refresh(&event.product).await?;

    let product_ids = all_related_product_ids(&event.product).await?;

    IndexProducts { product_ids }.dispatch().await?;

    Ok(())
}

/// Port of `Webkul\Product\Listeners\Product::afterUpdate`: refreshes the product's flat rows,
/// then reindexes the inventory, prices and search documents of the product and its relatives.
#[listener]
pub async fn after_update(event: Event<ProductUpdated>) -> laravel::Result<()> {
    FlatIndexer.refresh(&event.product).await?;

    let product_ids = all_related_product_ids(&event.product).await?;

    queue::chain((
        UpdateCreateInventoryIndex {
            product_ids: product_ids.clone(),
        },
        UpdateCreatePriceIndex {
            product_ids: product_ids.clone(),
        },
        IndexProducts { product_ids },
    ))
    .await?;

    Ok(())
}

/// Port of `Webkul\Product\Listeners\Product::beforeDelete`: queues the removal of the product
/// (and a configurable's variants) from the search index, and the reindexing of the related
/// products that survive it.
#[listener]
pub async fn before_delete(event: Event<ProductDeleting>) -> laravel::Result<()> {
    let Some(product) = Product::find(event.product_id).await? else {
        return Ok(());
    };

    let deleted_ids = deleted_product_ids(&product).await?;

    DeleteProducts {
        product_ids: deleted_ids.clone(),
    }
    .dispatch()
    .await?;

    let reindex_ids: Vec<u32> = all_related_product_ids(&product)
        .await?
        .into_iter()
        .filter(|id| !deleted_ids.contains(id))
        .collect();

    if !reindex_ids.is_empty() {
        IndexProducts {
            product_ids: reindex_ids,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// Port of `Webkul\Product\Listeners\Category::afterUpdate`: the flat rows of the products in
/// the category or below it take its new name.
#[listener]
pub async fn after_category_update(event: Event<CategoryUpdated>) -> laravel::Result<()> {
    let product_ids: Vec<u32> = db::table("product_categories")
        .join(
            "categories",
            col("categories.id").eq(col("product_categories.category_id")),
        )
        .filter(col("categories._lft").between(event.category._lft, event.category._rgt))
        .pluck("product_categories.product_id")
        .await?;

    FlatIndexer.refresh_derived_columns(&product_ids).await
}

/// Port of `Webkul\Product\Listeners\Category::afterDelete`.
#[listener]
pub async fn after_category_delete(_: Event<CategoryDeleted>) -> laravel::Result<()> {
    FlatIndexer.refresh_all_derived_columns().await
}

/// Port of `Webkul\Product\Listeners\AttributeFamily::afterUpdate`: the flat rows of the family's
/// products take its new name.
#[listener]
pub async fn after_attribute_family_update(event: Event<AttributeFamilyUpdated>) -> laravel::Result<()> {
    let product_ids: Vec<u32> = Product::query()
        .filter(Product::attribute_family_id.eq(Some(event.attribute_family.id)))
        .pluck(Product::id)
        .await?;

    FlatIndexer.refresh_derived_columns(&product_ids).await
}

/// Port of `Webkul\Product\Listeners\InventorySource::afterDelete`: the quantities of every flat
/// row, now without the source's stock.
#[listener]
pub async fn after_inventory_source_delete(_: Event<InventorySourceDeleted>) -> laravel::Result<()> {
    FlatIndexer.refresh_all_derived_columns().await
}

/// `checkout.order.save.after` → `Webkul\Product\Listeners\Order::afterCancelOrCreate`.
#[listener]
pub async fn after_order_create(event: Event<OrderSaved>) -> laravel::Result<()> {
    after_cancel_or_create(&event.order).await
}

/// `sales.order.cancel.after` → `Webkul\Product\Listeners\Order::afterCancelOrCreate`.
#[listener]
pub async fn after_order_cancel(event: Event<OrderCanceled>) -> laravel::Result<()> {
    after_cancel_or_create(&event.order).await
}

/// Port of `Order::afterCancelOrCreate`: the stock of every product the order holds is reindexed.
async fn after_cancel_or_create(order: &Order) -> laravel::Result<()> {
    let product_ids = unique(
        OrderItem::query()
            .filter(OrderItem::order_id.eq(order.id))
            .order_by(OrderItem::id)
            .get()
            .await?
            .into_iter()
            .map(|item| item.product_id),
    );

    reindex_stock(product_ids).await
}

/// Port of `Webkul\Product\Listeners\Refund::afterCreate`: the stock of every product refunded
/// is reindexed.
#[listener]
pub async fn after_refund_create(event: Event<RefundSaved>) -> laravel::Result<()> {
    let product_ids = unique(
        RefundItem::query()
            .filter(RefundItem::refund_id.eq(Some(event.refund.id)))
            .filter(RefundItem::parent_id.is_null())
            .order_by(RefundItem::id)
            .get()
            .await?
            .into_iter()
            .map(|item| item.product_id),
    );

    reindex_stock(product_ids).await
}

/// `->pluck('product_id')->filter()->unique()->values()`.
fn unique(product_ids: impl Iterator<Item = Option<u32>>) -> Vec<u32> {
    let mut unique = Vec::new();

    for product_id in product_ids.flatten().filter(|product_id| *product_id != 0) {
        if !unique.contains(&product_id) {
            unique.push(product_id);
        }
    }

    unique
}

/// The flat rows' derived columns, then `UpdateCreateInventoryIndex::dispatch($productIds)`.
async fn reindex_stock(product_ids: Vec<u32>) -> laravel::Result<()> {
    FlatIndexer.refresh_derived_columns(&product_ids).await?;

    UpdateCreateInventoryIndex { product_ids }.dispatch().await?;

    Ok(())
}

/// Port of `Webkul\Product\Listeners\Import::afterBatchIndexing`: rewrites the admin locale flat
/// rows of the batch's products.
#[listener]
pub async fn after_batch_indexing(event: Event<ImportBatchIndexed>) -> laravel::Result<()> {
    let skus: Vec<String> = event
        .batch
        .data
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| match &row["sku"] {
            serde_json::Value::String(sku) => sku.clone(),
            serde_json::Value::Null => String::new(),
            other => other.to_string(),
        })
        .collect();

    let products = Product::query().filter(Product::sku.is_in(skus)).get().await?;

    FlatIndexer.refresh_admin_locale(&products).await
}

/// Port of `Product::getDeletedProductIds`: the product and a configurable's variants.
async fn deleted_product_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    let mut deleted_ids = vec![product.id];

    if product.r#type == "configurable" {
        deleted_ids.extend(variant_ids(product).await?);
    }

    Ok(deleted_ids)
}

/// Port of `Product::getAllRelatedProductIds`: the product with the configurable, bundles and
/// groups a simple product belongs to, or a configurable's variants before it.
pub async fn all_related_product_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    let mut product_ids = vec![product.id];

    match product.r#type.as_str() {
        "simple" => {
            if let Some(parent_id) = product.parent_id.filter(|parent_id| *parent_id != 0) {
                product_ids.push(parent_id);
            }

            product_ids.extend(parent_bundle_product_ids(product).await?);
            product_ids.extend(parent_group_product_ids(product).await?);
        }
        "configurable" => {
            let mut ids = variant_ids(product).await?;
            ids.extend(product_ids);
            product_ids = ids;
        }
        _ => {}
    }

    Ok(product_ids)
}

/// `$product->variants->pluck('id')`.
async fn variant_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    Ok(Product::query()
        .filter(Product::parent_id.eq(product.id))
        .order_by(Product::id)
        .get()
        .await?
        .into_iter()
        .map(|variant| variant.id)
        .collect())
}

/// Port of `Product::getParentBundleProductIds`: the bundle of each bundle option the product is
/// offered in.
async fn parent_bundle_product_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    let option_products = ProductBundleOptionProduct::query()
        .filter(ProductBundleOptionProduct::product_id.eq(product.id))
        .order_by(ProductBundleOptionProduct::id)
        .get()
        .await?;

    let mut product_ids = Vec::with_capacity(option_products.len());

    for option_product in option_products {
        if let Some(option) = ProductBundleOption::find(option_product.product_bundle_option_id).await? {
            product_ids.push(option.product_id);
        }
    }

    Ok(product_ids)
}

/// Port of `Product::getParentGroupProductIds`: the grouped products the product is part of.
async fn parent_group_product_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    Ok(ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::associated_product_id.eq(product.id))
        .order_by(ProductGroupedProduct::id)
        .get()
        .await?
        .into_iter()
        .map(|grouped| grouped.product_id)
        .collect())
}
