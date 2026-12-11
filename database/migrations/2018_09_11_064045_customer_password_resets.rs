// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2018_09_11_064045_customer_password_resets.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customer_password_resets", |table| {
            table.string("email");
            table.index("email");
            table.string("token");
            table.timestamp("created_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
