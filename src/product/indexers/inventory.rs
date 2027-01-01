//! Port of `Webkul\Product\Helpers\Indexers\Inventory`: the `product_inventory_indices` rows.

use std::collections::HashMap;

use laravel::db::{self, Values, col};
use laravel::stream::TryStreamExt;
use serde_json::{Value, json};

use super::BATCH_SIZE;
use crate::models::product::{Product, ProductInventory, ProductInventoryIndex, ProductOrderedInventory};
use crate::support::core;

/// Port of `Webkul\Product\Helpers\Indexers\Inventory`: each product's salable quantity per
/// channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct InventoryIndexer;

impl InventoryIndexer {
    /// Port of `Inventory::reindexFull`: the simple and virtual products, batch by batch.
    pub async fn reindex_full(&self) -> laravel::Result<()> {
        let mut pages = Product::query()
            .filter(Product::r#type.is_in(["simple", "virtual"]))
            .chunk_by_id(BATCH_SIZE as u64);

        while let Some(products) = pages.try_next().await? {
            self.reindex_batch(&products).await?;
        }

        Ok(())
    }

    /// Port of `AbstractIndexer::reindexRows`: the products, batch by batch.
    pub async fn reindex_rows(&self, products: &[Product]) -> laravel::Result<()> {
        for batch in products.chunks(BATCH_SIZE) {
            self.reindex_batch(batch).await?;
        }

        Ok(())
    }

    /// Port of `Inventory::reindexBatch`: updates the changed indices and inserts the missing ones.
    pub async fn reindex_batch(&self, products: &[Product]) -> laravel::Result<()> {
        let core = core::load().await?;
        let channel_sources = channel_inventory_source_ids().await?;
        let mut new_indices = Vec::new();
        let mut changed = Vec::new();
        let mut restocked = Vec::new();

        let ids: Vec<u32> = products.iter().map(|product| product.id).collect();
        let held = crate::inventory::holds::held(&ids).await?;
        let mut inventories = by_product(
            ProductInventory::query()
                .filter(ProductInventory::product_id.is_in(ids.clone()))
                .get()
                .await?,
            |inventory| inventory.product_id,
        );
        let mut ordered_inventories = by_product(
            ProductOrderedInventory::query()
                .filter(ProductOrderedInventory::product_id.is_in(ids.clone()))
                .order_by(ProductOrderedInventory::id)
                .get()
                .await?,
            |ordered| ordered.product_id,
        );
        let mut indices = by_product(
            ProductInventoryIndex::query()
                .filter(ProductInventoryIndex::product_id.is_in(ids))
                .order_by(ProductInventoryIndex::id)
                .get()
                .await?,
            |index| index.product_id,
        );

        for product in products {
            let inventories = inventories.remove(&product.id).unwrap_or_default();
            let ordered_inventories = ordered_inventories.remove(&product.id).unwrap_or_default();
            let indices = indices.remove(&product.id).unwrap_or_default();

            for channel in core.all_channels() {
                let source_ids: Vec<u32> = channel_sources
                    .iter()
                    .filter(|(channel_id, _)| *channel_id == channel.id)
                    .map(|(_, source_id)| *source_id)
                    .collect();

                let mut qty: i32 = inventories
                    .iter()
                    .filter(|inventory| source_ids.contains(&inventory.inventory_source_id))
                    .map(|inventory| inventory.qty)
                    .sum();

                if let Some(ordered) = ordered_inventories
                    .iter()
                    .find(|ordered| ordered.channel_id == channel.id)
                {
                    qty -= ordered.qty;
                }
                if held.contains(&product.id) {
                    qty = qty.min(0);
                }

                let previous = indices.iter().find(|index| index.channel_id == channel.id);
                if qty > 0 && previous.is_none_or(|index| index.qty <= 0) {
                    restocked.push(product.id);
                }
                match previous {
                    Some(index) if index.qty != qty => changed.push(json!({"id":index.id,"qty":qty})),
                    Some(_) => {}
                    None => new_indices.push(
                        Values::new()
                            .set("qty", qty)
                            .set("product_id", product.id)
                            .set("channel_id", channel.id),
                    ),
                }
            }
        }

        if !changed.is_empty() {
            let changed = Value::Array(changed);
            db::query!(
                "UPDATE product_inventory_indices i SET qty=c.qty,updated_at=now()
                FROM jsonb_to_recordset({changed}) AS c(id bigint,qty integer) WHERE i.id=c.id"
            )
            .statement()
            .await?;
        }
        if !new_indices.is_empty() {
            db::table("product_inventory_indices").insert(new_indices).await?;
        }

        crate::shop::stock_alerts::enqueue(restocked).await
    }
}

fn by_product<T>(rows: Vec<T>, product_id: impl Fn(&T) -> u32) -> HashMap<u32, Vec<T>> {
    let mut groups: HashMap<u32, Vec<T>> = HashMap::new();
    for row in rows {
        groups.entry(product_id(&row)).or_default().push(row);
    }
    groups
}

/// `$channel->inventory_sources->where('status', 1)`: each channel's active inventory sources.
async fn channel_inventory_source_ids() -> laravel::Result<Vec<(u32, u32)>> {
    let rows: Vec<(u32, u32)> = db::table("channel_inventory_sources")
        .join(
            "inventory_sources",
            col("inventory_sources.id").eq(col("channel_inventory_sources.inventory_source_id")),
        )
        .filter(col("inventory_sources.status").eq(true))
        .select([
            "channel_inventory_sources.channel_id",
            "channel_inventory_sources.inventory_source_id",
        ])
        .get()
        .await?;

    Ok(rows)
}
