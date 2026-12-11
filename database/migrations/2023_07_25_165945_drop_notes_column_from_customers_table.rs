// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2023_07_25_165945_drop_notes_column_from_customers_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("customers", |table| {
            table.drop_column(["notes"]);
        })
        .await?;

    Ok(())
}
