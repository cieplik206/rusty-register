// Ported from database/migrations/2014_10_12_100000_create_password_resets_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("password_resets", |table| {
            table.string("email");
            table.index("email");
            table.string("token");
            table.timestamp("created_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
