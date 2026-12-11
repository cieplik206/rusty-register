// Ported from packages/Webkul/Category/src/Providers/../Database/Migrations/2019_07_31_143339_create_category_filterable_attributes_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("category_filterable_attributes", |table| {
            table.integer("category_id").unsigned();
            table.integer("attribute_id").unsigned();
            table.foreign(["category_id"]).references("categories", ["id"]).name("category_filterable_attributes_category_id_foreign").cascade_on_delete();
            table.foreign(["attribute_id"]).references("attributes", ["id"]).name("category_filterable_attributes_attribute_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
