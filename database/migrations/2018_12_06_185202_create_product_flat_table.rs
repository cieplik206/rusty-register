// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2018_12_06_185202_create_product_flat_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_flat", |table| {
            table.increments("id");
            table.string("sku");
            table.string("type").nullable();
            table.string("product_number").nullable();
            table.string("name").nullable();
            table.text("short_description").nullable();
            table.text("description").nullable();
            table.string("url_key").nullable();
            table.boolean("new").nullable();
            table.boolean("featured").nullable();
            table.boolean("status").nullable();
            table.text("meta_title").nullable();
            table.text("meta_keywords").nullable();
            table.text("meta_description").nullable();
            table.decimal("price", 12, 4).nullable();
            table.decimal("special_price", 12, 4).nullable();
            table.date("special_price_from").nullable();
            table.date("special_price_to").nullable();
            table.decimal("weight", 12, 4).nullable();
            table.date_time("created_at").precision(0).nullable();
            table.string("locale").nullable();
            table.string("channel").nullable();
            table.integer("attribute_family_id").unsigned().nullable();
            table.integer("product_id").unsigned();
            table.date_time("updated_at").precision(0).nullable();
            table.integer("parent_id").unsigned().nullable();
            table.boolean("visible_individually").nullable();
            table.unique(["product_id", "channel", "locale"]).name("product_flat_unique_index");
            table.foreign(["attribute_family_id"]).references("attribute_families", ["id"]).name("product_flat_attribute_family_id_foreign").restrict_on_delete();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_flat_product_id_foreign").cascade_on_delete();
            table.foreign(["parent_id"]).references("product_flat", ["id"]).name("product_flat_parent_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
