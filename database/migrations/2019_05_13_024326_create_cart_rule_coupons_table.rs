// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024326_create_cart_rule_coupons_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rule_coupons", |table| {
            table.increments("id");
            table.string("code").nullable();
            table.integer("usage_limit").unsigned().default("0");
            table.integer("usage_per_customer").unsigned().default("0");
            table.integer("times_used").unsigned().default("0");
            table.integer("type").unsigned().default("0");
            table.boolean("is_primary").default(false);
            table.date("expired_at").nullable();
            table.integer("cart_rule_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["cart_rule_id"]).references("cart_rules", ["id"]).name("cart_rule_coupons_cart_rule_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
