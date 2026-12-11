// Ported from database/migrations/2022_10_04_144444_create_job_batches_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An application's own initial migrations may already have created this framework table...
    if tx.schema().has_table("job_batches").await? {
        return Ok(());
    }

    tx.schema()
        .create("job_batches", |table| {
            table.string("id");
            table.primary("id");
            table.string("name");
            table.integer("total_jobs");
            table.integer("pending_jobs");
            table.integer("failed_jobs");
            table.text("failed_job_ids");
            table.medium_text("options").nullable();
            table.integer("cancelled_at").nullable();
            table.integer("created_at");
            table.integer("finished_at").nullable();
        })
        .await?;

    Ok(())
}
