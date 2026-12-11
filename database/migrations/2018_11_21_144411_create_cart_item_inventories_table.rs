// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2018_11_21_144411_create_cart_item_inventories_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_item_inventories", |table| {
            table.increments("id");
            table.integer("qty").unsigned().default("0");
            table.integer("inventory_source_id").unsigned().nullable();
            table.integer("cart_item_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
