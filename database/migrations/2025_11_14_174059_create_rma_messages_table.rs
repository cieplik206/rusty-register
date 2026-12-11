// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174059_create_rma_messages_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_messages", |table| {
            table.increments("id");
            table.integer("rma_id").unsigned();
            table.long_text("message");
            table.long_text("attachment_path").nullable();
            table.long_text("attachment").nullable();
            table.boolean("is_admin").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["rma_id"]).references("rma", ["id"]).name("rma_messages_rma_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
