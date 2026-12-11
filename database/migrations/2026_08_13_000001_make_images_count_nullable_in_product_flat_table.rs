// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2026_08_13_000001_make_images_count_nullable_in_product_flat_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_flat", |table| {
            table.integer("images_count").nullable().default("0").change();
        })
        .await?;

    Ok(())
}
