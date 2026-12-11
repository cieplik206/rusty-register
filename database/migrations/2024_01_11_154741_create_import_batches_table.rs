// Ported from packages/Webkul/DataTransfer/src/Providers/../Database/Migrations/2024_01_11_154741_create_import_batches_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("import_batches", |table| {
            table.increments("id");
            table.string("state").default("pending");
            table.jsonb("data");
            table.jsonb("summary").nullable();
            table.integer("import_id").unsigned();
            table.foreign(["import_id"]).references("imports", ["id"]).name("import_batches_import_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
