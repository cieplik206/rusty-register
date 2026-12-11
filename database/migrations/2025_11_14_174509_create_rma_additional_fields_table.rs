// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174509_create_rma_additional_fields_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_additional_fields", |table| {
            table.increments("id");
            table.integer("rma_id").unsigned().nullable();
            table.integer("rma_custom_field_id").unsigned().nullable();
            table.string("value").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["rma_id"]).references("rma", ["id"]).name("rma_additional_fields_rma_id_foreign").cascade_on_delete();
            table.foreign(["rma_custom_field_id"]).references("rma_custom_fields", ["id"]).name("rma_additional_fields_rma_custom_field_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
