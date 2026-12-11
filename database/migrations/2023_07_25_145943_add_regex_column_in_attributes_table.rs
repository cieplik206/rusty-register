// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2023_07_25_145943_add_regex_column_in_attributes_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attributes", |table| {
            table.string("regex").nullable().after("validation");
        })
        .await?;

    Ok(())
}
