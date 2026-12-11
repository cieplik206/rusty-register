// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024321_create_cart_rules_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rules", |table| {
            table.increments("id");
            table.string("name").nullable();
            table.string("description").nullable();
            table.date_time("starts_from").precision(0).nullable();
            table.date_time("ends_till").precision(0).nullable();
            table.boolean("status").default(false);
            table.integer("coupon_type").default("1");
            table.boolean("use_auto_generation").default(false);
            table.integer("usage_per_customer").default("0");
            table.integer("uses_per_coupon").default("0");
            table.integer("times_used").unsigned().default("0");
            table.tiny_integer("condition_type").default("1");
            table.jsonb("conditions").nullable();
            table.boolean("end_other_rules").default(false);
            table.boolean("uses_attribute_conditions").default(false);
            table.string("action_type").nullable();
            table.decimal("discount_amount", 12, 4).default("0");
            table.integer("discount_quantity").default("1");
            table.string("discount_step").default("1");
            table.boolean("apply_to_shipping").default(false);
            table.boolean("free_shipping").default(false);
            table.integer("sort_order").unsigned().default("0");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
