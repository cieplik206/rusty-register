// Ported from packages/Webkul/User/src/Providers/../Database/Migrations/2026_09_23_120000_add_two_factor_last_used_window_to_admins.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("admins", |table| {
            table.big_integer("two_factor_last_used_window").unsigned().nullable().after("two_factor_verified_at");
        })
        .await?;

    Ok(())
}
