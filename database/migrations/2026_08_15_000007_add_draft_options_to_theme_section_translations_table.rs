// Ported from packages/Webkul/Theme/src/Providers/../Database/Migrations/2026_08_15_000007_add_draft_options_to_theme_section_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("theme_section_translations", |table| {
            table.json("draft_options").nullable().after("options");
        })
        .await?;

    Ok(())
}
