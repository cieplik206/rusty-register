// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2020_11_26_150644_create_marketing_campaigns_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("marketing_campaigns", |table| {
            table.increments("id");
            table.string("name");
            table.string("subject");
            table.boolean("status").default(false);
            table.string("spooling").nullable();
            table.integer("channel_id").unsigned().nullable();
            table.integer("customer_group_id").unsigned().nullable();
            table.integer("marketing_template_id").unsigned().nullable();
            table.integer("marketing_event_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("marketing_campaigns_channel_id_foreign").null_on_delete();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("marketing_campaigns_customer_group_id_foreign").null_on_delete();
            table.foreign(["marketing_template_id"]).references("marketing_templates", ["id"]).name("marketing_campaigns_marketing_template_id_foreign").null_on_delete();
            table.foreign(["marketing_event_id"]).references("marketing_events", ["id"]).name("marketing_campaigns_marketing_event_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
