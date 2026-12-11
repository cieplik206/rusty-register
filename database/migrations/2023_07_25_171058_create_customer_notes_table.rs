// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2023_07_25_171058_create_customer_notes_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customer_notes", |table| {
            table.id();
            table.integer("customer_id").unsigned().nullable();
            table.text("note");
            table.boolean("customer_notified").default(false);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("customer_notes_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
