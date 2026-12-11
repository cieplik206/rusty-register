//! Port of `packages/Webkul/Product/src/Helpers/Indexers`: the product flat, inventory and price
//! indices, and the Elasticsearch product documents.

mod elastic_search;
mod flat;
mod inventory;
mod price;

pub use elastic_search::ElasticSearchIndexer;
pub use flat::FlatIndexer;
pub use inventory::InventoryIndexer;
pub use price::PriceIndexer;

/// `AbstractIndexer::BATCH_SIZE`.
const BATCH_SIZE: usize = 100;

/// `AbstractIndexer::SPECIAL_PRICE_FROM_ATTRIBUTE_ID`.
const SPECIAL_PRICE_FROM_ATTRIBUTE_ID: u32 = 14;

/// `AbstractIndexer::SPECIAL_PRICE_TO_ATTRIBUTE_ID`.
const SPECIAL_PRICE_TO_ATTRIBUTE_ID: u32 = 15;
