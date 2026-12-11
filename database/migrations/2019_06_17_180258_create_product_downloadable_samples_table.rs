// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2019_06_17_180258_create_product_downloadable_samples_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_downloadable_samples", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.string("url").nullable();
            table.string("file").nullable();
            table.string("file_name").nullable();
            table.string("type");
            table.integer("sort_order").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_downloadable_samples_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
