// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2018_07_05_140832_create_attribute_options_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attribute_options", |table| {
            table.increments("id");
            table.integer("attribute_id").unsigned();
            table.string("admin_name").nullable();
            table.integer("sort_order").nullable();
            table.string("swatch_value").nullable();
            table.foreign(["attribute_id"]).references("attributes", ["id"]).name("attribute_options_attribute_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
