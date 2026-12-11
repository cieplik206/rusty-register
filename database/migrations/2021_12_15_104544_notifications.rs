// Ported from packages/Webkul/Notification/src/Providers/../Database/Migrations/2021_12_15_104544_notifications.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notifications", |table| {
            table.increments("id");
            table.string("type");
            table.boolean("read").default(false);
            table.integer("order_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_id"]).references("orders", ["id"]).name("notifications_order_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
