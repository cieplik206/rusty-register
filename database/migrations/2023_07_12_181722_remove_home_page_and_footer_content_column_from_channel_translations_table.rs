// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2023_07_12_181722_remove_home_page_and_footer_content_column_from_channel_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("channel_translations", |table| {
            table.drop_column(["home_page_content", "footer_content"]);
        })
        .await?;

    Ok(())
}
