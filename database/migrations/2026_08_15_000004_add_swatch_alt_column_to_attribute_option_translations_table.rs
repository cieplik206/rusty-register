// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2026_08_15_000004_add_swatch_alt_column_to_attribute_option_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attribute_option_translations", |table| {
            table.text("swatch_alt").nullable().after("label");
        })
        .await?;

    Ok(())
}
