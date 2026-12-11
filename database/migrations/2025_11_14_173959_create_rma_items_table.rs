// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_173959_create_rma_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_items", |table| {
            table.increments("id");
            table.integer("rma_id").unsigned().nullable();
            table.integer("rma_reason_id").unsigned().nullable();
            table.integer("order_item_id").unsigned().nullable();
            table.integer("variant_id").unsigned().nullable();
            table.integer("quantity").unsigned();
            table.string("resolution").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["rma_id"]).references("rma", ["id"]).name("rma_items_rma_id_foreign").cascade_on_delete();
            table.foreign(["rma_reason_id"]).references("rma_reasons", ["id"]).name("rma_items_rma_reason_id_foreign").null_on_delete();
            table.foreign(["order_item_id"]).references("order_items", ["id"]).name("rma_items_order_item_id_foreign").cascade_on_delete();
            table.foreign(["variant_id"]).references("products", ["id"]).name("rma_items_variant_id_foreign").restrict_on_delete();
        })
        .await?;

    Ok(())
}
