// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174205_create_rma_rules_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_rules", |table| {
            table.increments("id");
            table.string("name").nullable();
            table.string("description").nullable();
            table.boolean("status").nullable();
            table.integer("return_period").nullable();
            table.boolean("default").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
