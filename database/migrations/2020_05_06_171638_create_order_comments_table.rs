// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2020_05_06_171638_create_order_comments_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_comments", |table| {
            table.increments("id");
            table.integer("order_id").unsigned().nullable();
            table.text("comment");
            table.boolean("customer_notified").default(false);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("order_comments_order_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
