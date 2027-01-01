//! Products that must not be sold whatever their stock says. Every channel offers none of them while any
//! source holds them, and the stock other systems report stays recorded for the day they are released.

use laravel::{Result, db};
use serde_json::json;

use crate::models::product::Product;
use crate::product::indexers::InventoryIndexer;

/// Holds the product for the named source, or releases it when no reason is left. Says whether anything changed.
pub async fn set(product_id: u32, source: &str, reasons: &[String]) -> Result<bool> {
    let changed = if reasons.is_empty() {
        db::query!("DELETE FROM product_sale_holds WHERE product_id={product_id} AND source={source}")
            .delete()
            .await?
    } else {
        let reasons = json!(reasons);
        db::query!(
            "INSERT INTO product_sale_holds(product_id,source,reasons) VALUES({product_id},{source},{reasons})
            ON CONFLICT(product_id,source) DO UPDATE SET reasons=EXCLUDED.reasons
            WHERE product_sale_holds.reasons IS DISTINCT FROM EXCLUDED.reasons"
        )
        .update()
        .await?
    };
    if changed > 0
        && let Some(product) = Product::find(product_id).await?
    {
        InventoryIndexer.reindex_rows(&[product]).await?;
    }
    Ok(changed > 0)
}

/// The products among these that some source holds.
pub async fn held(product_ids: &[u32]) -> Result<std::collections::HashSet<u32>> {
    if product_ids.is_empty() {
        return Ok(Default::default());
    }
    Ok(db::table("product_sale_holds")
        .filter(db::col("product_id").is_in(product_ids.to_vec()))
        .distinct()
        .pluck::<u32>("product_id")
        .await?
        .into_iter()
        .collect())
}
