// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2018_07_27_113956_create_product_inventories_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_inventories", |table| {
            table.increments("id");
            table.integer("qty").default("0");
            table.integer("product_id").unsigned();
            table.integer("vendor_id").default("0");
            table.integer("inventory_source_id").unsigned();
            table.unique(["product_id", "inventory_source_id", "vendor_id"]).name("product_source_vendor_index_unique");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_inventories_product_id_foreign").cascade_on_delete();
            table.foreign(["inventory_source_id"]).references("inventory_sources", ["id"]).name("product_inventories_inventory_source_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
