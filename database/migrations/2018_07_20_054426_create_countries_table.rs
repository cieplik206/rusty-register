// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_07_20_054426_create_countries_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("countries", |table| {
            table.increments("id");
            table.string("code");
            table.string("name");
        })
        .await?;

    Ok(())
}
