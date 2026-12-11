//! The events catalog rule price indexing is announced with (`promotions.catalog_rule.reindex.*`).

use laravel::event::Event;

/// `promotions.catalog_rule.reindex.before`: the catalog rule prices of the products are about to
/// be reindexed.
#[derive(Clone, Debug, Event)]
pub struct CatalogRulePricesReindexing {
    pub product_ids: Option<Vec<u32>>,
}

/// `promotions.catalog_rule.update.before`: the catalog rule is about to be updated, so the prices
/// it indexed are due to be dropped.
#[derive(Clone, Debug, Event)]
pub struct CatalogRuleUpdating {
    pub catalog_rule_id: u32,
}

/// `promotions.catalog_rule.reindex.after`: the catalog rule prices of the products were
/// reindexed.
#[derive(Clone, Debug, Event)]
pub struct CatalogRulePricesReindexed {
    pub product_ids: Option<Vec<u32>>,
}
