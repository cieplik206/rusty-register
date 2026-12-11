// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2019_06_17_180314_create_product_downloadable_sample_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_downloadable_sample_translations", |table| {
            table.increments("id");
            table.integer("product_downloadable_sample_id").unsigned();
            table.string("locale");
            table.text("title").nullable();
            table.foreign(["product_downloadable_sample_id"]).references("product_downloadable_samples", ["id"]).name("sample_translations_sample_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
