// Ported from packages/Webkul/CMS/src/Providers/../Database/Migrations/2020_01_14_191854_create_cms_page_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cms_page_translations", |table| {
            table.increments("id");
            table.string("page_title");
            table.string("url_key");
            table.long_text("html_content").nullable();
            table.text("meta_title").nullable();
            table.text("meta_description").nullable();
            table.text("meta_keywords").nullable();
            table.string("locale");
            table.integer("cms_page_id").unsigned();
            table.unique(["cms_page_id", "url_key", "locale"]).name("cms_page_translations_cms_page_id_url_key_locale_unique");
            table.foreign(["cms_page_id"]).references("cms_pages", ["id"]).name("cms_page_translations_cms_page_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
