// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2024_06_04_130600_make_email_unique_per_channel.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("customers", |table| {
            table.drop_unique("customers_email_unique");
            table.unique(["email", "channel_id"]).name("customers_email_channel_unique");
        })
        .await?;

    Ok(())
}
