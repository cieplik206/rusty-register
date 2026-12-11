// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2026_08_15_000003_add_logo_alt_column_to_channel_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("channel_translations", |table| {
            table.text("logo_alt").nullable().after("maintenance_mode_text");
        })
        .await?;

    Ok(())
}
