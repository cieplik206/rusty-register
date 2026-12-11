// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2018_09_05_150444_create_cart_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart", |table| {
            table.increments("id");
            table.string("customer_email").nullable();
            table.string("customer_first_name").nullable();
            table.string("customer_last_name").nullable();
            table.string("shipping_method").nullable();
            table.string("coupon_code").nullable();
            table.boolean("is_gift").default(false);
            table.integer("items_count").nullable();
            table.decimal("items_qty", 12, 4).nullable();
            table.decimal("exchange_rate", 12, 4).nullable();
            table.string("global_currency_code").nullable();
            table.string("base_currency_code").nullable();
            table.string("channel_currency_code").nullable();
            table.string("cart_currency_code").nullable();
            table.decimal("grand_total", 12, 4).nullable().default("0");
            table.decimal("base_grand_total", 12, 4).nullable().default("0");
            table.decimal("sub_total", 12, 4).nullable().default("0");
            table.decimal("base_sub_total", 12, 4).nullable().default("0");
            table.decimal("tax_total", 12, 4).nullable().default("0");
            table.decimal("base_tax_total", 12, 4).nullable().default("0");
            table.decimal("discount_amount", 12, 4).nullable().default("0");
            table.decimal("base_discount_amount", 12, 4).nullable().default("0");
            table.string("checkout_method").nullable();
            table.boolean("is_guest").nullable();
            table.boolean("is_active").nullable().default(true);
            table.string("applied_cart_rule_ids").nullable();
            table.integer("customer_id").unsigned().nullable();
            table.integer("channel_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("cart_customer_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("cart_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
