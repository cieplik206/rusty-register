// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2024_03_07_193421_rename_address1_column_in_addresses_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("addresses", |table| {
            table.rename_column("address1", "address");
            table.drop_column(["address2"]);
        })
        .await?;

    Ok(())
}
