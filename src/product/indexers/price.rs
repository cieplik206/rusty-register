//! Port of `Webkul\Product\Helpers\Indexers\Price`: the `product_price_indices` rows.

use laravel::db::{self, Values, col};
use laravel::stream::TryStreamExt;

use super::{BATCH_SIZE, SPECIAL_PRICE_FROM_ATTRIBUTE_ID, SPECIAL_PRICE_TO_ATTRIBUTE_ID};
use crate::models::core::Channel;
use crate::models::customer::CustomerGroup;
use crate::models::product::{Product, ProductPriceIndex};
use crate::product::data::Loader;
use crate::product::events::{ProductPricesReindexed, ProductPricesReindexing};
use crate::product::repository;
use crate::product::types::{self, PriceIndices};
use crate::support::core;

/// Port of `Webkul\Product\Helpers\Indexers\Price`: the `product_price_indices` rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct PriceIndexer;

impl PriceIndexer {
    /// Port of `Price::reindexProducts`: reindexes the prices of the given products.
    pub async fn reindex_products(&self, product_ids: &[u32]) -> laravel::Result<()> {
        for batch_ids in product_ids.chunks(BATCH_SIZE) {
            let products = Product::query()
                .filter(Product::id.is_in(batch_ids))
                .order_by(Product::id)
                .get()
                .await?;

            self.reindex_batch(&products).await?;
        }

        Ok(())
    }

    /// Port of `Price::reindexSelective`: reindexes the products whose special price or catalog
    /// rule price starts or ends today, with their composite parents, announcing
    /// `catalog.product.price.reindex.before` and `.after` with their ids.
    pub async fn reindex_selective(&self) -> laravel::Result<()> {
        ProductPricesReindexing { product_ids: None }.dispatch().await?;

        let today = types::today();
        let yesterday = today.yesterday()?;
        let (today, yesterday) = (today.to_string(), yesterday.to_string());
        let (from_id, to_id) = (SPECIAL_PRICE_FROM_ATTRIBUTE_ID, SPECIAL_PRICE_TO_ATTRIBUTE_ID);

        let due_ids: Vec<u32> = db::query!(
            "SELECT products.id FROM products
             INNER JOIN product_attribute_values AS special_price_from_pav
                ON products.id = special_price_from_pav.product_id
                AND special_price_from_pav.attribute_id = {from_id}
             INNER JOIN product_attribute_values AS special_price_to_pav
                ON products.id = special_price_to_pav.product_id
                AND special_price_to_pav.attribute_id = {to_id}
             LEFT JOIN catalog_rule_product_prices
                ON products.id = catalog_rule_product_prices.product_id
             WHERE special_price_from_pav.date_value = {today}
                OR special_price_to_pav.date_value = {yesterday}
                OR catalog_rule_product_prices.rule_date = {yesterday}
             GROUP BY products.id
             ORDER BY products.id"
        )
        .select_as::<u32>()
        .await?;

        let mut product_ids = Vec::new();

        for batch_ids in due_ids.chunks(BATCH_SIZE) {
            let products = Product::query()
                .filter(Product::id.is_in(batch_ids))
                .order_by(Product::id)
                .get()
                .await?;

            self.reindex_batch(&products).await?;

            product_ids.extend(products.iter().map(|product| product.id));
        }

        let mut unique_ids: Vec<u32> = Vec::with_capacity(product_ids.len());
        for id in product_ids {
            if !unique_ids.contains(&id) {
                unique_ids.push(id);
            }
        }

        let parent_ids = self.reindex_composite_parents_of(&unique_ids).await?;
        unique_ids.extend(parent_ids);

        ProductPricesReindexed {
            product_ids: Some(unique_ids.clone()),
        }
        .dispatch()
        .await?;
        crate::events::ProductPricesReindexed {
            product_ids: unique_ids,
        }
        .dispatch()
        .await?;

        Ok(())
    }

    /// Port of `Price::reindexFull`: reindexes every product in batches, announcing
    /// `catalog.product.price.reindex.before` and `.after` without product ids.
    pub async fn reindex_full(&self) -> laravel::Result<()> {
        ProductPricesReindexing { product_ids: None }.dispatch().await?;

        let mut pages = Product::query().chunk_by_id(BATCH_SIZE as u64);

        while let Some(products) = pages.try_next().await? {
            self.reindex_batch(&products).await?;
        }

        ProductPricesReindexed { product_ids: None }.dispatch().await?;
        crate::events::ProductPricesReindexed {
            product_ids: Vec::new(),
        }
        .dispatch()
        .await?;

        Ok(())
    }

    /// Port of `AbstractIndexer::reindexRows`: the products, batch by batch.
    pub async fn reindex_rows(&self, products: &[Product]) -> laravel::Result<()> {
        for batch in products.chunks(BATCH_SIZE) {
            self.reindex_batch(batch).await?;
        }

        Ok(())
    }

    /// Port of `Price::reindexBatch`: each product's prices on each channel for each customer
    /// group, updating the changed indices and inserting the missing ones.
    pub async fn reindex_batch(&self, products: &[Product]) -> laravel::Result<()> {
        core::load().await?;
        // `getChannels()`: every channel, as the indexer reads them when it runs.
        let channels = Channel::query().order_by(Channel::id).get().await?;
        let customer_groups = CustomerGroup::query().order_by(CustomerGroup::id).get().await?;
        let mut loader = Loader::new();
        let mut new_indices = Vec::new();

        for product in products {
            let data = loader.load(product).await?;

            for channel in &channels {
                for customer_group in &customer_groups {
                    let indices = types::PriceIndexer::new(channel.id, customer_group.id).indices(&data);

                    let existing = data.price_indices.iter().find(|index| {
                        index.channel_id == channel.id
                            && index.customer_group_id == Some(customer_group.id)
                            && index.product_id == product.id
                    });

                    match existing {
                        Some(index) if is_index_changed(index, &indices) => {
                            db::table("product_price_indices")
                                .filter(col("id").eq(index.id))
                                .update(index_values(&indices).set("updated_at", laravel::now()))
                                .await?;
                        }
                        Some(_) => {}
                        None => new_indices.push(
                            index_values(&indices)
                                .set("product_id", product.id)
                                .set("channel_id", channel.id)
                                .set("customer_group_id", customer_group.id),
                        ),
                    }
                }
            }
        }

        if !new_indices.is_empty() {
            db::table("product_price_indices").insert(new_indices).await?;
        }

        Ok(())
    }

    /// Port of `Price::reindexCompositeParentsOf`: reindexes the composite products built from
    /// the products, returning their ids.
    async fn reindex_composite_parents_of(&self, product_ids: &[u32]) -> laravel::Result<Vec<u32>> {
        let parent_ids: Vec<u32> = repository::composite_parent_ids(product_ids)
            .await?
            .into_iter()
            .filter(|id| !product_ids.contains(id))
            .collect();

        self.reindex_products(&parent_ids).await?;

        Ok(parent_ids)
    }
}

/// The price columns of an index row.
fn index_values(indices: &PriceIndices) -> Values {
    Values::new()
        .set("min_price", indices.min_price)
        .set("regular_min_price", indices.regular_min_price)
        .set("max_price", indices.max_price)
        .set("regular_max_price", indices.regular_max_price)
}

/// `Price::isIndexChanged`: whether a stored price differs from the new one, at the stored
/// precision.
fn is_index_changed(index: &ProductPriceIndex, indices: &PriceIndices) -> bool {
    let differs = |stored: &laravel::numeric::Decimal, new: f64| {
        let stored = stored.to_f64().unwrap_or_default();
        (stored - (new * 10_000.0).round() / 10_000.0).abs() > f64::EPSILON
    };

    differs(&index.min_price, indices.min_price)
        || differs(&index.regular_min_price, indices.regular_min_price)
        || differs(&index.max_price, indices.max_price)
        || differs(&index.regular_max_price, indices.regular_max_price)
}
