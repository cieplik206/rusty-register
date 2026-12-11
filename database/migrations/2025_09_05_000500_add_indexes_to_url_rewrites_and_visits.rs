// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2025_09_05_000500_add_indexes_to_url_rewrites_and_visits.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("url_rewrites", |table| {
            table.index(["entity_type", "request_path", "locale"]).name("url_rewrites_et_rp_lc_idx");
        })
        .await?;

    Ok(())
}
