// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2018_09_05_150915_create_cart_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_items", |table| {
            table.increments("id");
            table.integer("quantity").unsigned().default("0");
            table.string("sku").nullable();
            table.string("type").nullable();
            table.string("name").nullable();
            table.string("coupon_code").nullable();
            table.decimal("weight", 12, 4).default("0");
            table.decimal("total_weight", 12, 4).default("0");
            table.decimal("base_total_weight", 12, 4).default("0");
            table.decimal("price", 12, 4).default("1");
            table.decimal("base_price", 12, 4).default("0");
            table.decimal("custom_price", 12, 4).nullable();
            table.decimal("total", 12, 4).default("0");
            table.decimal("base_total", 12, 4).default("0");
            table.decimal("tax_percent", 12, 4).nullable().default("0");
            table.decimal("tax_amount", 12, 4).nullable().default("0");
            table.decimal("base_tax_amount", 12, 4).nullable().default("0");
            table.decimal("discount_percent", 12, 4).default("0");
            table.decimal("discount_amount", 12, 4).default("0");
            table.decimal("base_discount_amount", 12, 4).default("0");
            table.integer("parent_id").unsigned().nullable();
            table.integer("product_id").unsigned();
            table.integer("cart_id").unsigned();
            table.integer("tax_category_id").unsigned().nullable();
            table.string("applied_cart_rule_ids").nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["parent_id"]).references("cart_items", ["id"]).name("cart_items_parent_id_foreign").cascade_on_delete();
            table.foreign(["product_id"]).references("products", ["id"]).name("cart_items_product_id_foreign").cascade_on_delete();
            table.foreign(["cart_id"]).references("cart", ["id"]).name("cart_items_cart_id_foreign").cascade_on_delete();
            table.foreign(["tax_category_id"]).references("tax_categories", ["id"]).name("cart_items_tax_category_id_foreign");
        })
        .await?;

    Ok(())
}
