// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2018_07_27_113941_create_product_images_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_images", |table| {
            table.increments("id");
            table.string("type").nullable();
            table.string("path");
            table.integer("product_id").unsigned();
            table.integer("position").unsigned().default("0");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_images_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
