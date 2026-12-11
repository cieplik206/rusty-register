// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2026_09_04_000001_drop_duplicate_channel_pivot_indexes.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("channel_locales", |table| {
            table.drop_index("channel_locales_cid_lid_idx");
        })
        .await?;

    tx.schema()
        .alter("channel_currencies", |table| {
            table.drop_index("channel_currencies_cid_cyid_idx");
        })
        .await?;

    Ok(())
}
