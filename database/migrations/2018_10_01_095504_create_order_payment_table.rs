// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2018_10_01_095504_create_order_payment_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_payment", |table| {
            table.increments("id");
            table.integer("order_id").unsigned().nullable();
            table.string("method");
            table.string("method_title").nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("order_payment_order_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
