// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2025_09_05_000100_add_indexes_to_channels_tables.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("channels", |table| {
            table.index(["hostname"]).name("channels_hostname_idx");
        })
        .await?;

    tx.schema()
        .alter("channel_locales", |table| {
            table.index(["channel_id", "locale_id"]).name("channel_locales_cid_lid_idx");
        })
        .await?;

    tx.schema()
        .alter("channel_currencies", |table| {
            table.index(["channel_id", "currency_id"]).name("channel_currencies_cid_cyid_idx");
        })
        .await?;

    Ok(())
}
