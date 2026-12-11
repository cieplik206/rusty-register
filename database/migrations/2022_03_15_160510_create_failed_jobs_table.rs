// Ported from database/migrations/2022_03_15_160510_create_failed_jobs_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An application's own initial migrations may already have created this framework table...
    if tx.schema().has_table("failed_jobs").await? {
        return Ok(());
    }

    tx.schema()
        .create("failed_jobs", |table| {
            table.id();
            table.string("uuid");
            table.unique("uuid");
            table.text("connection");
            table.text("queue");
            table.long_text("payload");
            table.long_text("exception");
            table.timestamp("failed_at").precision(0).use_current();
        })
        .await?;

    Ok(())
}
