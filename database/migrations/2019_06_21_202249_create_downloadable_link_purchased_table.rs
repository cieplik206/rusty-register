// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2019_06_21_202249_create_downloadable_link_purchased_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("downloadable_link_purchased", |table| {
            table.increments("id");
            table.string("product_name").nullable();
            table.string("name").nullable();
            table.string("url").nullable();
            table.string("file").nullable();
            table.string("file_name").nullable();
            table.string("type");
            table.integer("download_bought").default("0");
            table.integer("download_used").default("0");
            table.string("status").nullable();
            table.integer("customer_id").unsigned();
            table.integer("order_id").unsigned();
            table.integer("order_item_id").unsigned();
            table.integer("download_canceled").default("0");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("downloadable_link_purchased_customer_id_foreign").cascade_on_delete();
            table.foreign(["order_id"]).references("orders", ["id"]).name("downloadable_link_purchased_order_id_foreign").cascade_on_delete();
            table.foreign(["order_item_id"]).references("order_items", ["id"]).name("downloadable_link_purchased_order_item_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
