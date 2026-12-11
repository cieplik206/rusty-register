// Ported from database/migrations/2014_10_12_000000_create_users_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An application's own initial migrations may already have created this framework table...
    if tx.schema().has_table("users").await? {
        return Ok(());
    }

    tx.schema()
        .create("users", |table| {
            table.increments("id");
            table.string("name");
            table.string("email");
            table.unique("email");
            table.string("password");
            table.string("remember_token").length(100).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
