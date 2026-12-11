// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2023_12_11_054614_add_channel_id_column_in_product_price_indices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_price_indices", |table| {
            table.integer("channel_id").unsigned().default("1").after("customer_group_id");
            table.drop_foreign("product_price_indices_product_id_foreign");
            table.drop_foreign("product_price_indices_customer_group_id_foreign");
            table.drop_unique("product_price_indices_product_id_customer_group_id_unique");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_price_indices_product_id_foreign").cascade_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("product_price_indices_customer_group_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("product_price_indices_channel_id_foreign").cascade_on_delete();
            table.unique(["product_id", "customer_group_id", "channel_id"]).name("price_indices_product_id_customer_group_id_channel_id_unique");
        })
        .await?;

    Ok(())
}
