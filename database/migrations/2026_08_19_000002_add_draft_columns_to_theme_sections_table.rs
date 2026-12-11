// Ported from packages/Webkul/Theme/src/Providers/../Database/Migrations/2026_08_19_000002_add_draft_columns_to_theme_sections_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("theme_sections", |table| {
            table.boolean("draft_status").nullable().after("status");
            table.integer("draft_sort_order").nullable().after("sort_order");
        })
        .await?;

    Ok(())
}
