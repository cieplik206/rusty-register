// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2018_07_05_140856_create_attribute_option_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attribute_option_translations", |table| {
            table.increments("id");
            table.integer("attribute_option_id").unsigned();
            table.string("locale");
            table.text("label").nullable();
            table.unique(["attribute_option_id", "locale"]).name("attribute_option_locale_unique");
            table.foreign(["attribute_option_id"]).references("attribute_options", ["id"]).name("attribute_option_translations_attribute_option_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
