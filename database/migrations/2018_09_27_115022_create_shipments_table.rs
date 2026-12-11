// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2018_09_27_115022_create_shipments_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("shipments", |table| {
            table.increments("id");
            table.string("status").nullable();
            table.integer("total_qty").nullable();
            table.integer("total_weight").nullable();
            table.string("carrier_code").nullable();
            table.string("carrier_title").nullable();
            table.text("track_number").nullable();
            table.boolean("email_sent").default(false);
            table.integer("customer_id").unsigned().nullable();
            table.string("customer_type").nullable();
            table.integer("order_id").unsigned();
            table.integer("order_address_id").unsigned().nullable();
            table.integer("inventory_source_id").unsigned().nullable();
            table.string("inventory_source_name").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("shipments_order_id_foreign").cascade_on_delete();
            table.foreign(["inventory_source_id"]).references("inventory_sources", ["id"]).name("shipments_inventory_source_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
