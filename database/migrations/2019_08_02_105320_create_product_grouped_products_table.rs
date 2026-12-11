// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2019_08_02_105320_create_product_grouped_products_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_grouped_products", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.integer("associated_product_id").unsigned();
            table.integer("qty").default("0");
            table.integer("sort_order").default("0");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_grouped_products_product_id_foreign").cascade_on_delete();
            table.foreign(["associated_product_id"]).references("products", ["id"]).name("product_grouped_products_associated_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
