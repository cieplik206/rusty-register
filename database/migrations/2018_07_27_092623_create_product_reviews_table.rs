// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2018_07_27_092623_create_product_reviews_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_reviews", |table| {
            table.increments("id");
            table.string("name").default("");
            table.string("title");
            table.integer("rating");
            table.text("comment").nullable();
            table.string("status");
            table.integer("product_id").unsigned();
            table.integer("customer_id").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_reviews_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
