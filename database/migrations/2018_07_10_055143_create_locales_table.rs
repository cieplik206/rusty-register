// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_07_10_055143_create_locales_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("locales", |table| {
            table.increments("id");
            table.string("code");
            table.unique("code");
            table.string("name");
            table.enumeration("direction", ["ltr", "rtl"]).default("ltr");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
