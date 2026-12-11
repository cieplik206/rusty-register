// Ported from packages/Webkul/CatalogRule/src/Providers/../Database/Migrations/2019_12_06_101110_create_catalog_rule_products_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("catalog_rule_products", |table| {
            table.increments("id");
            table.date_time("starts_from").precision(0).nullable();
            table.date_time("ends_till").precision(0).nullable();
            table.boolean("end_other_rules").default(false);
            table.string("action_type").nullable();
            table.decimal("discount_amount", 12, 4).default("0");
            table.integer("sort_order").unsigned().default("0");
            table.integer("product_id").unsigned();
            table.integer("customer_group_id").unsigned();
            table.integer("catalog_rule_id").unsigned();
            table.integer("channel_id").unsigned();
            table.foreign(["product_id"]).references("products", ["id"]).name("catalog_rule_products_product_id_foreign").cascade_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("catalog_rule_products_customer_group_id_foreign").cascade_on_delete();
            table.foreign(["catalog_rule_id"]).references("catalog_rules", ["id"]).name("catalog_rule_products_catalog_rule_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("catalog_rule_products_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
