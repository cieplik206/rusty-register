//! Bagisto's product jobs (`Webkul\Product\Jobs\*`).

use laravel::queue::{Queueable, job};

use super::indexers::{InventoryIndexer, PriceIndexer};
use crate::models::product::Product;

/// `$productRepository->whereIn('id', $ids)->orderByRaw(orderByField('id', $ids))->get()`: the
/// products, in the order of the ids.
async fn products_in_order(product_ids: &[u32]) -> laravel::Result<Vec<Product>> {
    let mut products = Product::query().filter(Product::id.is_in(product_ids)).get().await?;

    products.sort_by_key(|product| product_ids.iter().position(|id| *id == product.id));

    Ok(products)
}

/// Port of `Webkul\Product\Jobs\UpdateCreateInventoryIndex`: reindexes the inventory of these
/// products.
#[derive(Queueable)]
pub struct UpdateCreateInventoryIndex {
    pub product_ids: Vec<u32>,
}

#[job]
impl UpdateCreateInventoryIndex {
    async fn handle(self) -> laravel::Result<()> {
        if self.product_ids.is_empty() {
            return Ok(());
        }

        InventoryIndexer
            .reindex_rows(&products_in_order(&self.product_ids).await?)
            .await
    }
}

/// Port of `Webkul\Product\Jobs\UpdateCreatePriceIndex`: reindexes the prices of these products.
#[derive(Queueable)]
pub struct UpdateCreatePriceIndex {
    pub product_ids: Vec<u32>,
}

#[job]
impl UpdateCreatePriceIndex {
    async fn handle(self) -> laravel::Result<()> {
        if self.product_ids.is_empty() {
            return Ok(());
        }

        PriceIndexer
            .reindex_rows(&products_in_order(&self.product_ids).await?)
            .await
    }
}

/// Port of `Webkul\Product\Jobs\Search\*`: the jobs that keep the search engine's product index in
/// step with the catalog.
pub mod search {
    use laravel::queue::{Queueable, job};

    use super::products_in_order;
    use crate::product::search::SearchIndexer;

    /// Port of `Webkul\Product\Jobs\Search\IndexProducts`: (re)indexes these products in the
    /// search engine.
    #[derive(Queueable)]
    pub struct IndexProducts {
        pub product_ids: Vec<u32>,
    }

    #[job]
    impl IndexProducts {
        async fn handle(self) -> laravel::Result<()> {
            let products = products_in_order(&self.product_ids).await?;

            SearchIndexer::resolve().await?.index_batch(&products).await
        }
    }

    /// Port of `Webkul\Product\Jobs\Search\DeleteProducts`: removes these products from the search
    /// engine's index.
    #[derive(Queueable)]
    pub struct DeleteProducts {
        pub product_ids: Vec<u32>,
    }

    #[job]
    impl DeleteProducts {
        async fn handle(self) -> laravel::Result<()> {
            SearchIndexer::resolve().await?.delete_batch(&self.product_ids).await
        }
    }
}
