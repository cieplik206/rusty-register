// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2023_10_12_090446_add_tax_category_id_column_in_order_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("order_items", |table| {
            table.integer("tax_category_id").unsigned().nullable().after("order_id");
            table.foreign(["tax_category_id"]).references("tax_categories", ["id"]).name("order_items_tax_category_id_foreign");
        })
        .await?;

    Ok(())
}
