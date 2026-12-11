// Ported from packages/Webkul/CatalogRule/src/Providers/../Database/Migrations/2019_12_03_184732_create_catalog_rule_customer_groups_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("catalog_rule_customer_groups", |table| {
            table.integer("catalog_rule_id").unsigned();
            table.integer("customer_group_id").unsigned();
            table.primary(["catalog_rule_id", "customer_group_id"]).name("catalog_rule_id_customer_group_id_primary");
            table.foreign(["catalog_rule_id"]).references("catalog_rules", ["id"]).name("catalog_rule_customer_groups_catalog_rule_id_foreign").cascade_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("catalog_rule_customer_groups_customer_group_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
