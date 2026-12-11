// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_07_20_054502_create_currencies_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("currencies", |table| {
            table.increments("id");
            table.string("code");
            table.string("name");
            table.string("symbol").nullable();
            table.integer("decimal").unsigned().default("2");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
