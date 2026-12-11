// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2018_10_03_025230_create_wishlist_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("wishlist", |table| {
            table.increments("id");
            table.integer("channel_id").unsigned();
            table.integer("product_id").unsigned();
            table.integer("customer_id").unsigned();
            table.jsonb("item_options").nullable();
            table.date("moved_to_cart").nullable();
            table.boolean("shared").nullable();
            table.date("time_of_moving").nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("wishlist_channel_id_foreign").cascade_on_delete();
            table.foreign(["product_id"]).references("products", ["id"]).name("wishlist_product_id_foreign").cascade_on_delete();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("wishlist_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
