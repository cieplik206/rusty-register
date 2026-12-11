// Ported from database/migrations/2026_02_03_151925_create_cache_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An application's own initial migrations may already have created this framework table...
    if tx.schema().has_table("cache").await? {
        return Ok(());
    }

    tx.schema()
        .create("cache", |table| {
            table.string("key");
            table.primary("key");
            table.medium_text("value");
            table.integer("expiration");
        })
        .await?;

    tx.schema()
        .create("cache_locks", |table| {
            table.string("key");
            table.primary("key");
            table.string("owner");
            table.integer("expiration");
        })
        .await?;

    Ok(())
}
