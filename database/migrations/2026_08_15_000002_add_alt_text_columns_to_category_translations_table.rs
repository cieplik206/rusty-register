// Ported from packages/Webkul/Category/src/Providers/../Database/Migrations/2026_08_15_000002_add_alt_text_columns_to_category_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("category_translations", |table| {
            table.text("logo_alt").nullable().after("meta_keywords");
            table.text("banner_alt").nullable().after("logo_alt");
        })
        .await?;

    Ok(())
}
