// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2019_08_20_170510_create_product_bundle_options_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_bundle_options", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.string("type");
            table.boolean("is_required").default(true);
            table.integer("sort_order").default("0");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_bundle_options_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
