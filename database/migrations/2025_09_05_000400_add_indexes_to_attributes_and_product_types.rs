// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2025_09_05_000400_add_indexes_to_attributes_and_product_types.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attributes", |table| {
            table.index(["code"]).name("attributes_code_index");
        })
        .await?;

    Ok(())
}
