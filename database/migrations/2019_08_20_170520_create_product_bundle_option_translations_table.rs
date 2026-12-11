// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2019_08_20_170520_create_product_bundle_option_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_bundle_option_translations", |table| {
            table.increments("id");
            table.string("locale");
            table.text("label").nullable();
            table.integer("product_bundle_option_id").unsigned();
            table.unique(["product_bundle_option_id", "locale"]).name("product_bundle_option_translations_option_id_locale_unique");
            table.foreign(["product_bundle_option_id"]).references("product_bundle_options", ["id"]).name("product_bundle_option_translations_option_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
