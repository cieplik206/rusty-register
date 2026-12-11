// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2026_04_09_120100_change_tax_category_id_fk_on_order_items_to_null_on_delete.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("order_items", |table| {
            table.drop_foreign("order_items_tax_category_id_foreign");
            table.foreign(["tax_category_id"]).references("tax_categories", ["id"]).name("order_items_tax_category_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
