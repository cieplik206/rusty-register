//! The events product price indexing is announced with (`catalog.product.price.reindex.*`).

use laravel::event::Event;

/// `catalog.product.price.reindex.before`: product prices are about to be reindexed, all of them
/// when `product_ids` is `None`.
#[derive(Clone, Debug, Event)]
pub struct ProductPricesReindexing {
    pub product_ids: Option<Vec<u32>>,
}

/// `catalog.product.price.reindex.after`: product prices were reindexed, all of them when
/// `product_ids` is `None`.
#[derive(Clone, Debug, Event)]
pub struct ProductPricesReindexed {
    pub product_ids: Option<Vec<u32>>,
}
