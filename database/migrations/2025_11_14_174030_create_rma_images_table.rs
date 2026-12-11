// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174030_create_rma_images_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_images", |table| {
            table.increments("id");
            table.integer("rma_id").unsigned();
            table.string("path").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["rma_id"]).references("rma", ["id"]).name("rma_images_rma_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
