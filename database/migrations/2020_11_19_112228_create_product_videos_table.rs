// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2020_11_19_112228_create_product_videos_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_videos", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.string("type").nullable();
            table.string("path");
            table.integer("position").unsigned().default("0");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_videos_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
