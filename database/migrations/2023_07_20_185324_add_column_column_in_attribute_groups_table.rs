// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2023_07_20_185324_add_column_column_in_attribute_groups_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attribute_groups", |table| {
            table.integer("column").default("1").after("name");
        })
        .await?;

    Ok(())
}
