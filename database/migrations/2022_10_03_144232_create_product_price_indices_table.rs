// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2022_10_03_144232_create_product_price_indices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_price_indices", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.integer("customer_group_id").unsigned().nullable();
            table.decimal("min_price", 12, 4).default("0");
            table.decimal("regular_min_price", 12, 4).default("0");
            table.decimal("max_price", 12, 4).default("0");
            table.decimal("regular_max_price", 12, 4).default("0");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.unique(["product_id", "customer_group_id"]).name("product_price_indices_product_id_customer_group_id_unique");
            table.foreign(["product_id"]).references("products", ["id"]).name("product_price_indices_product_id_foreign").cascade_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("product_price_indices_customer_group_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
