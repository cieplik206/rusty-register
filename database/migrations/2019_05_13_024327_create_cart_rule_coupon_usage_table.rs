// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024327_create_cart_rule_coupon_usage_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rule_coupon_usage", |table| {
            table.increments("id");
            table.integer("times_used").default("0");
            table.integer("cart_rule_coupon_id").unsigned();
            table.integer("customer_id").unsigned();
            table.foreign(["cart_rule_coupon_id"]).references("cart_rule_coupons", ["id"]).name("cart_rule_coupon_usage_cart_rule_coupon_id_foreign").cascade_on_delete();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("cart_rule_coupon_usage_customer_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
