// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2026_09_04_000002_drop_duplicate_attributes_code_index.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attributes", |table| {
            table.drop_index("attributes_code_index");
        })
        .await?;

    Ok(())
}
