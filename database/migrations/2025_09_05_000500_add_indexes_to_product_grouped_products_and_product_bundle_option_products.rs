// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2025_09_05_000500_add_indexes_to_product_grouped_products_and_product_bundle_option_products.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_grouped_products", |table| {
            table.index(["product_id"]).name("pgp_product_id_idx");
        })
        .await?;

    tx.schema()
        .alter("product_bundle_option_products", |table| {
            table.index(["product_bundle_option_id"]).name("pbop_option_id_idx");
        })
        .await?;

    Ok(())
}
