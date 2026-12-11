// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2023_05_26_213120_create_compare_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("compare_items", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.integer("customer_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["product_id"]).references("products", ["id"]).name("compare_items_product_id_foreign").cascade_on_delete().cascade_on_update();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("compare_items_customer_id_foreign").cascade_on_delete().cascade_on_update();
        })
        .await?;

    Ok(())
}
