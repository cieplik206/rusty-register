// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2019_08_20_170528_create_product_bundle_option_products_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_bundle_option_products", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.integer("product_bundle_option_id").unsigned();
            table.integer("qty").default("0");
            table.boolean("is_user_defined").default(true);
            table.boolean("is_default").default(false);
            table.integer("sort_order").default("0");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_bundle_option_products_product_id_foreign").cascade_on_delete();
            table.foreign(["product_bundle_option_id"]).references("product_bundle_options", ["id"]).name("product_bundle_option_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
