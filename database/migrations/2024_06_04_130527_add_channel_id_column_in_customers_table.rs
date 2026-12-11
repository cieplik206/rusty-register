// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2024_06_04_130527_add_channel_id_column_in_customers_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("customers", |table| {
            table.integer("channel_id").unsigned().nullable().after("customer_group_id");
            table.foreign(["channel_id"]).references("channels", ["id"]).name("customers_channel_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
