// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_09_20_060658_create_core_config_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("core_config", |table| {
            table.increments("id");
            table.string("code");
            table.text("value");
            table.string("channel_code").nullable();
            table.string("locale_code").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
