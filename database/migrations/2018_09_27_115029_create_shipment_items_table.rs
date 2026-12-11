// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2018_09_27_115029_create_shipment_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shipment_items", |table| {
            table.increments("id");
            table.string("name").nullable();
            table.string("description").nullable();
            table.string("sku").nullable();
            table.integer("qty").nullable();
            table.integer("weight").nullable();
            table.decimal("price", 12, 4).nullable().default("0");
            table.decimal("base_price", 12, 4).nullable().default("0");
            table.decimal("total", 12, 4).nullable().default("0");
            table.decimal("base_total", 12, 4).nullable().default("0");
            table.integer("product_id").unsigned().nullable();
            table.string("product_type").nullable();
            table.integer("order_item_id").unsigned().nullable();
            table.integer("shipment_id").unsigned();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["shipment_id"]).references("shipments", ["id"]).name("shipment_items_shipment_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
