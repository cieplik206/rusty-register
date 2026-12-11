// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2020_05_21_171500_create_product_customer_group_prices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_customer_group_prices", |table| {
            table.id();
            table.integer("qty").default("0");
            table.string("value_type");
            table.decimal("value", 12, 4).default("0");
            table.integer("product_id").unsigned();
            table.integer("customer_group_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_customer_group_prices_product_id_foreign").cascade_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("product_customer_group_prices_customer_group_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
