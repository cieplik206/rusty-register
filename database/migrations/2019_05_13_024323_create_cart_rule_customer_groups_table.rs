// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024323_create_cart_rule_customer_groups_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rule_customer_groups", |table| {
            table.integer("cart_rule_id").unsigned();
            table.integer("customer_group_id").unsigned();
            table.primary(["cart_rule_id", "customer_group_id"]).name("cart_rule_customer_groups_cart_rule_id_customer_group_id_primary");
            table.foreign(["cart_rule_id"]).references("cart_rules", ["id"]).name("cart_rule_customer_groups_cart_rule_id_foreign").cascade_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("cart_rule_customer_groups_customer_group_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
