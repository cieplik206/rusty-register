// Ported from packages/Webkul/EUWithdrawal/src/Providers/../Database/Migrations/2026_05_27_114230_create_eu_withdrawals_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("eu_withdrawals", |table| {
            table.id();
            table.uuid("uuid");
            table.unique("uuid");
            table.integer("order_id").unsigned();
            table.integer("customer_id").unsigned().nullable();
            table.boolean("is_guest").default(false);
            table.string("customer_email");
            table.integer("channel_id").unsigned();
            table.string("locale").length(10);
            table.text("reason_text").nullable();
            table.timestamp("received_at").precision(0);
            table.timestamp("confirmation_sent_at").precision(0).nullable();
            table.timestamp("final_confirmation_sent_at").precision(0).nullable();
            table.string("confirmation_error").length(500).nullable();
            table.string("status").length(30).default("received");
            table.timestamp("declined_at").precision(0).nullable();
            table.string("declined_reason").length(500).nullable();
            table.integer("declined_by_user_id").unsigned().nullable();
            table.timestamp("refunded_at").precision(0).nullable();
            table.integer("refunded_by_user_id").unsigned().nullable();
            table.string("refund_note").length(500).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.unique(["order_id"]).name("eu_withdrawals_order_id_unique");
            table.index(["customer_id"]).name("eu_withdrawals_customer_id_index");
            table.index(["channel_id", "status"]).name("eu_withdrawals_channel_id_status_index");
            table.index(["received_at"]).name("eu_withdrawals_received_at_index");
            table.foreign(["order_id"]).references("orders", ["id"]).name("eu_withdrawals_order_id_foreign").cascade_on_delete();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("eu_withdrawals_customer_id_foreign").null_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("eu_withdrawals_channel_id_foreign").restrict_on_delete();
            table.foreign(["declined_by_user_id"]).references("admins", ["id"]).name("eu_withdrawals_declined_by_user_id_foreign").null_on_delete();
            table.foreign(["refunded_by_user_id"]).references("admins", ["id"]).name("eu_withdrawals_refunded_by_user_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
