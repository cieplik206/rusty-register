// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2026_08_15_000001_create_product_image_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_image_translations", |table| {
            table.increments("id");
            table.integer("product_image_id").unsigned();
            table.string("locale");
            table.text("alt_text").nullable();
            table.unique(["product_image_id", "locale"]).name("image_translations_image_id_locale_unique");
            table.foreign(["product_image_id"]).references("product_images", ["id"]).name("image_translations_image_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
