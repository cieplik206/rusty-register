// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2023_09_20_102031_add_default_value_column_in_attributes_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attributes", |table| {
            table.integer("default_value").nullable().after("value_per_channel");
        })
        .await?;

    Ok(())
}
