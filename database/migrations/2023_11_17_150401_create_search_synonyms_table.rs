// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2023_11_17_150401_create_search_synonyms_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("search_synonyms", |table| {
            table.increments("id");
            table.string("name");
            table.text("terms");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
