// Ported from database/migrations/2020_12_27_121950_create_jobs_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An application's own initial migrations may already have created this framework table...
    if tx.schema().has_table("jobs").await? {
        return Ok(());
    }

    tx.schema()
        .create("jobs", |table| {
            table.id();
            table.string("queue");
            table.index("queue");
            table.long_text("payload");
            table.tiny_integer("attempts").unsigned();
            table.integer("reserved_at").unsigned().nullable();
            table.integer("available_at").unsigned();
            table.integer("created_at").unsigned();
        })
        .await?;

    Ok(())
}
