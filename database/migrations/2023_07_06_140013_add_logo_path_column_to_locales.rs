// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2023_07_06_140013_add_logo_path_column_to_locales.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("locales", |table| {
            table.string("logo_path").nullable().after("direction");
        })
        .await?;

    tx.query("update locales set logo_path = CONCAT('locales/', code, '.png') where logo_path is null").statement().await?;

    Ok(())
}
