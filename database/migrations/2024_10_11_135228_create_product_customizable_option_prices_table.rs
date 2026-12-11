// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2024_10_11_135228_create_product_customizable_option_prices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_customizable_option_prices", |table| {
            table.increments("id");
            table.text("label").nullable();
            table.decimal("price", 12, 4).default("0");
            table.integer("product_customizable_option_id").unsigned();
            table.integer("sort_order").default("0");
            table.foreign(["product_customizable_option_id"]).references("product_customizable_options", ["id"]).name("pcop_product_customizable_option_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
