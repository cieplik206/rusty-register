// Ported from packages/Webkul/Sitemap/src/Providers/../Database/Migrations/2024_07_17_172645_add_additional_column_to_sitemaps_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sitemaps", |table| {
            table.jsonb("additional").nullable().after("path");
        })
        .await?;

    Ok(())
}
