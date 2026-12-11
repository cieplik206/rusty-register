// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174134_create_rma_reason_resolutions_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_reason_resolutions", |table| {
            table.increments("id");
            table.integer("rma_reason_id").unsigned();
            table.string("resolution_type");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["rma_reason_id"]).references("rma_reasons", ["id"]).name("rma_reason_resolutions_rma_reason_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
