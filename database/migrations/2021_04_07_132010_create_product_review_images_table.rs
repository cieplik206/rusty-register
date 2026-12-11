// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2021_04_07_132010_create_product_review_images_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_review_images", |table| {
            table.increments("id");
            table.integer("review_id").unsigned();
            table.string("type").nullable();
            table.string("path");
            table.foreign(["review_id"]).references("product_reviews", ["id"]).name("product_review_images_review_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
