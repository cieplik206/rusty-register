// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174426_create_rma_custom_field_options_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_custom_field_options", |table| {
            table.increments("id");
            table.integer("rma_custom_field_id").unsigned();
            table.string("name").nullable();
            table.string("value").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["rma_custom_field_id"]).references("rma_custom_fields", ["id"]).name("rma_custom_field_options_rma_custom_field_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
