// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2022_10_08_134150_create_product_inventory_indices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_inventory_indices", |table| {
            table.increments("id");
            table.integer("qty").default("0");
            table.integer("product_id").unsigned();
            table.integer("channel_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.unique(["product_id", "channel_id"]).name("product_inventory_indices_product_id_channel_id_unique");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_inventory_indices_product_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("product_inventory_indices_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
