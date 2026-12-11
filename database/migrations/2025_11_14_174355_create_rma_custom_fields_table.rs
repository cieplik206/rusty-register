// Ported from packages/Webkul/RMA/src/Providers/../Database/Migrations/2025_11_14_174355_create_rma_custom_fields_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rma_custom_fields", |table| {
            table.increments("id");
            table.boolean("status").nullable().default(false);
            table.string("code");
            table.unique("code");
            table.string("label").nullable();
            table.string("type").nullable();
            table.boolean("is_required").nullable().default(false);
            table.integer("position").nullable().default("0");
            table.string("input_validation").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
