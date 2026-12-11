// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024325_create_cart_rule_customers_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rule_customers", |table| {
            table.increments("id");
            table.big_integer("times_used").unsigned().default("0");
            table.integer("customer_id").unsigned();
            table.integer("cart_rule_id").unsigned();
            table.foreign(["cart_rule_id"]).references("cart_rules", ["id"]).name("cart_rule_customers_cart_rule_id_foreign").cascade_on_delete();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("cart_rule_customers_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
