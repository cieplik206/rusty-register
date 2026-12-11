// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2024_01_19_170350_add_unique_id_column_in_product_customer_group_prices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_customer_group_prices", |table| {
            table.string("unique_id").nullable();
            table.unique("unique_id");
        })
        .await?;

    tx.query("update product_customer_group_prices set unique_id = CONCAT_WS('|', qty, product_id, customer_group_id)").statement().await?;

    Ok(())
}
