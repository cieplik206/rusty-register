// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2018_09_27_113154_create_orders_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.increments("id");
            table.string("increment_id");
            table.unique("increment_id");
            table.string("status").nullable();
            table.string("channel_name").nullable();
            table.boolean("is_guest").nullable();
            table.string("customer_email").nullable();
            table.string("customer_first_name").nullable();
            table.string("customer_last_name").nullable();
            table.string("shipping_method").nullable();
            table.string("shipping_title").nullable();
            table.string("shipping_description").nullable();
            table.string("coupon_code").nullable();
            table.boolean("is_gift").default(false);
            table.integer("total_item_count").nullable();
            table.integer("total_qty_ordered").nullable();
            table.string("base_currency_code").nullable();
            table.string("channel_currency_code").nullable();
            table.string("order_currency_code").nullable();
            table.decimal("grand_total", 12, 4).nullable().default("0");
            table.decimal("base_grand_total", 12, 4).nullable().default("0");
            table.decimal("grand_total_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_grand_total_invoiced", 12, 4).nullable().default("0");
            table.decimal("grand_total_refunded", 12, 4).nullable().default("0");
            table.decimal("base_grand_total_refunded", 12, 4).nullable().default("0");
            table.decimal("sub_total", 12, 4).nullable().default("0");
            table.decimal("base_sub_total", 12, 4).nullable().default("0");
            table.decimal("sub_total_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_sub_total_invoiced", 12, 4).nullable().default("0");
            table.decimal("sub_total_refunded", 12, 4).nullable().default("0");
            table.decimal("base_sub_total_refunded", 12, 4).nullable().default("0");
            table.decimal("discount_percent", 12, 4).nullable().default("0");
            table.decimal("discount_amount", 12, 4).nullable().default("0");
            table.decimal("base_discount_amount", 12, 4).nullable().default("0");
            table.decimal("discount_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_discount_invoiced", 12, 4).nullable().default("0");
            table.decimal("discount_refunded", 12, 4).nullable().default("0");
            table.decimal("base_discount_refunded", 12, 4).nullable().default("0");
            table.decimal("tax_amount", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount", 12, 4).nullable().default("0");
            table.decimal("tax_amount_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount_invoiced", 12, 4).nullable().default("0");
            table.decimal("tax_amount_refunded", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount_refunded", 12, 4).nullable().default("0");
            table.decimal("shipping_amount", 12, 4).nullable().default("0");
            table.decimal("base_shipping_amount", 12, 4).nullable().default("0");
            table.decimal("shipping_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_shipping_invoiced", 12, 4).nullable().default("0");
            table.decimal("shipping_refunded", 12, 4).nullable().default("0");
            table.decimal("base_shipping_refunded", 12, 4).nullable().default("0");
            table.decimal("shipping_discount_amount", 12, 4).nullable().default("0");
            table.decimal("base_shipping_discount_amount", 12, 4).nullable().default("0");
            table.integer("customer_id").unsigned().nullable();
            table.string("customer_type").nullable();
            table.integer("channel_id").unsigned().nullable();
            table.string("channel_type").nullable();
            table.integer("cart_id").nullable();
            table.string("applied_cart_rule_ids").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("orders_customer_id_foreign").null_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("orders_channel_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
