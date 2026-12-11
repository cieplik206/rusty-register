// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2019_09_11_184511_create_refunds_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("refunds", |table| {
            table.increments("id");
            table.string("increment_id").nullable();
            table.string("state").nullable();
            table.boolean("email_sent").default(false);
            table.integer("total_qty").nullable();
            table.string("base_currency_code").nullable();
            table.string("channel_currency_code").nullable();
            table.string("order_currency_code").nullable();
            table.decimal("adjustment_refund", 12, 4).nullable().default("0");
            table.decimal("base_adjustment_refund", 12, 4).nullable().default("0");
            table.decimal("adjustment_fee", 12, 4).nullable().default("0");
            table.decimal("base_adjustment_fee", 12, 4).nullable().default("0");
            table.decimal("sub_total", 12, 4).nullable().default("0");
            table.decimal("base_sub_total", 12, 4).nullable().default("0");
            table.decimal("grand_total", 12, 4).nullable().default("0");
            table.decimal("base_grand_total", 12, 4).nullable().default("0");
            table.decimal("shipping_amount", 12, 4).nullable().default("0");
            table.decimal("base_shipping_amount", 12, 4).nullable().default("0");
            table.decimal("tax_amount", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount", 12, 4).nullable().default("0");
            table.decimal("discount_percent", 12, 4).nullable().default("0");
            table.decimal("discount_amount", 12, 4).nullable().default("0");
            table.decimal("base_discount_amount", 12, 4).nullable().default("0");
            table.integer("order_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("refunds_order_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
