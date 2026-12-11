// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2024_06_03_174128_create_product_channels_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_channels", |table| {
            table.integer("product_id").unsigned();
            table.integer("channel_id").unsigned();
            table.unique(["product_id", "channel_id"]).name("product_channels_product_id_channel_id_unique");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_channels_product_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("product_channels_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
