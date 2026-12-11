// Ported from packages/Webkul/Category/src/Providers/../Database/Migrations/2018_07_21_142836_create_category_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("category_translations", |table| {
            table.increments("id");
            table.integer("category_id").unsigned();
            table.text("name");
            table.string("slug");
            table.string("url_path").length(2048).nullable();
            table.text("description").nullable();
            table.text("meta_title").nullable();
            table.text("meta_description").nullable();
            table.text("meta_keywords").nullable();
            table.integer("locale_id").unsigned().nullable();
            table.string("locale");
            table.unique(["category_id", "slug", "locale"]).name("category_translations_category_id_slug_locale_unique");
            table.foreign(["category_id"]).references("categories", ["id"]).name("category_translations_category_id_foreign").cascade_on_delete();
            table.foreign(["locale_id"]).references("locales", ["id"]).name("category_translations_locale_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
