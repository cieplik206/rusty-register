// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2019_09_11_184519_create_refund_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("refund_items", |table| {
            table.increments("id");
            table.integer("parent_id").unsigned().nullable();
            table.string("name").nullable();
            table.string("description").nullable();
            table.string("sku").nullable();
            table.integer("qty").nullable();
            table.decimal("price", 12, 4).default("0");
            table.decimal("base_price", 12, 4).default("0");
            table.decimal("total", 12, 4).default("0");
            table.decimal("base_total", 12, 4).default("0");
            table.decimal("tax_amount", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount", 12, 4).nullable().default("0");
            table.decimal("discount_percent", 12, 4).nullable().default("0");
            table.decimal("discount_amount", 12, 4).nullable().default("0");
            table.decimal("base_discount_amount", 12, 4).nullable().default("0");
            table.integer("product_id").unsigned().nullable();
            table.string("product_type").nullable();
            table.integer("order_item_id").unsigned().nullable();
            table.integer("refund_id").unsigned().nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["parent_id"]).references("refund_items", ["id"]).name("refund_items_parent_id_foreign").cascade_on_delete();
            table.foreign(["order_item_id"]).references("order_items", ["id"]).name("refund_items_order_item_id_foreign").cascade_on_delete();
            table.foreign(["refund_id"]).references("refunds", ["id"]).name("refund_items_refund_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
