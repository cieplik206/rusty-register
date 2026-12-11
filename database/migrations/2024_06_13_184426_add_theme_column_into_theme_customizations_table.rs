// Ported from packages/Webkul/Theme/src/Providers/../Database/Migrations/2024_06_13_184426_add_theme_column_into_theme_customizations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("theme_customizations", |table| {
            table.string("theme_code").nullable().default("default").after("id");
        })
        .await?;

    Ok(())
}
