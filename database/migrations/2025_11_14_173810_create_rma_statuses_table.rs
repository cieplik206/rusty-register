// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_173810_create_rma_statuses_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_statuses", |table| {
            table.increments("id");
            table.string("title").nullable();
            table.boolean("status").nullable();
            table.string("color").nullable();
            table.integer("default").nullable().default("0");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
