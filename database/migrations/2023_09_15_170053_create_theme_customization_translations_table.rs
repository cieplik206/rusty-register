// Ported from packages/Webkul/Theme/src/Providers/../Database/Migrations/2023_09_15_170053_create_theme_customization_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("theme_customization_translations", |table| {
            table.increments("id");
            table.integer("theme_customization_id").unsigned();
            table.string("locale");
            table.jsonb("options");
            table.foreign(["theme_customization_id"]).references("theme_customizations", ["id"]).name("theme_customization_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
