// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2025_09_05_000200_add_indexes_to_product_relation_tables.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_price_indices", |table| {
            table.index(["product_id", "customer_group_id"]).name("ppi_product_id_customer_group_id_idx");
        })
        .await?;

    tx.schema()
        .alter("product_channels", |table| {
            table.index(["product_id", "channel_id"]).name("pc_product_id_channel_id_idx");
        })
        .await?;

    Ok(())
}
