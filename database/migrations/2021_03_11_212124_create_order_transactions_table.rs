// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2021_03_11_212124_create_order_transactions_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_transactions", |table| {
            table.increments("id");
            table.string("transaction_id");
            table.string("status").nullable();
            table.string("type").nullable();
            table.decimal("amount", 12, 4).nullable().default("0");
            table.string("payment_method").nullable();
            table.jsonb("data").nullable();
            table.integer("invoice_id").unsigned();
            table.integer("order_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("order_transactions_order_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
