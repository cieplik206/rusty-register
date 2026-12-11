// Ported from packages/Webkul/Sitemap/src/Providers/../Database/Migrations/2022_04_01_094622_create_sitemaps_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sitemaps", |table| {
            table.increments("id");
            table.string("file_name");
            table.string("path");
            table.date_time("generated_at").precision(0).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
