use laravel::db::Transaction;

/// The newest level each external stock system reported, so that an older delivery cannot replace it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE stock_level_versions(
 product_id bigint NOT NULL REFERENCES products(id) ON DELETE CASCADE,
 inventory_source_id bigint NOT NULL REFERENCES inventory_sources(id) ON DELETE CASCADE,
 system text NOT NULL, exact boolean NOT NULL, version bigint NOT NULL, qty integer NOT NULL,
 reported_at timestamptz NOT NULL DEFAULT now(), PRIMARY KEY(product_id,inventory_source_id,system)
)",
    )
    .statement()
    .await?;
    tx.query("CREATE INDEX rr_api_movements_item ON rr_api_movements(item_id,created_at)")
        .statement()
        .await?;
    Ok(())
}
