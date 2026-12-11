// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2023_05_26_213105_create_wishlist_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("wishlist_items", |table| {
            table.increments("id");
            table.integer("channel_id").unsigned();
            table.integer("product_id").unsigned();
            table.integer("customer_id").unsigned();
            table.jsonb("additional").nullable();
            table.date("moved_to_cart").nullable();
            table.boolean("shared").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("wishlist_items_channel_id_foreign").cascade_on_delete();
            table.foreign(["product_id"]).references("products", ["id"]).name("wishlist_items_product_id_foreign").cascade_on_delete();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("wishlist_items_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
