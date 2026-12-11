// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2023_09_26_155709_add_columns_to_currencies.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("currencies", |table| {
            table.string("group_separator").default(",").after("decimal");
            table.string("decimal_separator").default(".").after("group_separator");
            table.string("currency_position").nullable().after("decimal_separator");
        })
        .await?;

    Ok(())
}
