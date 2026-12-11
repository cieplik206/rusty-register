// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2018_09_27_113207_create_order_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_items", |table| {
            table.increments("id");
            table.string("sku").nullable();
            table.string("type").nullable();
            table.string("name").nullable();
            table.string("coupon_code").nullable();
            table.decimal("weight", 12, 4).nullable().default("0");
            table.decimal("total_weight", 12, 4).nullable().default("0");
            table.integer("qty_ordered").nullable().default("0");
            table.integer("qty_shipped").nullable().default("0");
            table.integer("qty_invoiced").nullable().default("0");
            table.integer("qty_canceled").nullable().default("0");
            table.integer("qty_refunded").nullable().default("0");
            table.decimal("price", 12, 4).default("0");
            table.decimal("base_price", 12, 4).default("0");
            table.decimal("total", 12, 4).default("0");
            table.decimal("base_total", 12, 4).default("0");
            table.decimal("total_invoiced", 12, 4).default("0");
            table.decimal("base_total_invoiced", 12, 4).default("0");
            table.decimal("amount_refunded", 12, 4).default("0");
            table.decimal("base_amount_refunded", 12, 4).default("0");
            table.decimal("discount_percent", 12, 4).nullable().default("0");
            table.decimal("discount_amount", 12, 4).nullable().default("0");
            table.decimal("base_discount_amount", 12, 4).nullable().default("0");
            table.decimal("discount_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_discount_invoiced", 12, 4).nullable().default("0");
            table.decimal("discount_refunded", 12, 4).nullable().default("0");
            table.decimal("base_discount_refunded", 12, 4).nullable().default("0");
            table.decimal("tax_percent", 12, 4).nullable().default("0");
            table.decimal("tax_amount", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount", 12, 4).nullable().default("0");
            table.decimal("tax_amount_invoiced", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount_invoiced", 12, 4).nullable().default("0");
            table.decimal("tax_amount_refunded", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount_refunded", 12, 4).nullable().default("0");
            table.integer("product_id").unsigned().nullable();
            table.string("product_type").nullable();
            table.integer("order_id").unsigned().nullable();
            table.integer("parent_id").unsigned().nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("order_items_order_id_foreign").cascade_on_delete();
            table.foreign(["parent_id"]).references("order_items", ["id"]).name("order_items_parent_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
