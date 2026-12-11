// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2023_11_08_054614_add_code_column_in_attribute_groups_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attribute_groups", |table| {
            table.string("code").nullable().after("id");
        })
        .await?;

    Ok(())
}
