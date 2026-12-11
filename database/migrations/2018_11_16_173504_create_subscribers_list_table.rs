// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_11_16_173504_create_subscribers_list_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("subscribers_list", |table| {
            table.increments("id");
            table.string("email");
            table.boolean("is_subscribed").default(false);
            table.string("token").nullable();
            table.integer("customer_id").unsigned().nullable();
            table.integer("channel_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("subscribers_list_customer_id_foreign").null_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("subscribers_list_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
