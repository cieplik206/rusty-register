// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2026_04_09_120000_change_tax_category_id_fk_on_cart_items_to_null_on_delete.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("cart_items", |table| {
            table.drop_foreign("cart_items_tax_category_id_foreign");
            table.foreign(["tax_category_id"]).references("tax_categories", ["id"]).name("cart_items_tax_category_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
