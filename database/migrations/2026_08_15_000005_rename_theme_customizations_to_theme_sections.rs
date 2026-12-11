// Ported from packages/Webkul/Theme/src/Providers/../Database/Migrations/2026_08_15_000005_rename_theme_customizations_to_theme_sections.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().rename("theme_customizations", "theme_sections").await?;

    tx.schema().rename("theme_customization_translations", "theme_section_translations").await?;

    tx.schema()
        .alter("theme_section_translations", |table| {
            table.rename_column("theme_customization_id", "section_id");
        })
        .await?;

    Ok(())
}
