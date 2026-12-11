// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2024_01_19_170350_add_unique_id_column_in_product_attribute_values_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_attribute_values", |table| {
            table.string("unique_id").nullable();
            table.unique("unique_id");
        })
        .await?;

    tx.query("update product_attribute_values set unique_id = CONCAT_WS('|', channel, locale, product_id, attribute_id)").statement().await?;

    Ok(())
}
