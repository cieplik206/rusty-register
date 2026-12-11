// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_173812_create_rma_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma", |table| {
            table.increments("id");
            table.integer("order_id").unsigned();
            table.integer("rma_status_id").unsigned().nullable();
            table.string("package_condition").nullable();
            table.long_text("information").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("rma_order_id_foreign").cascade_on_delete();
            table.foreign(["rma_status_id"]).references("rma_statuses", ["id"]).name("rma_rma_status_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
