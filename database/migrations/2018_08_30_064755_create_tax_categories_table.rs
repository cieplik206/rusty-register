// Ported from packages/Webkul/Tax/src/Providers/../Database/Migrations/2018_08_30_064755_create_tax_categories_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tax_categories", |table| {
            table.increments("id");
            table.string("code");
            table.unique("code");
            table.string("name");
            table.long_text("description");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
