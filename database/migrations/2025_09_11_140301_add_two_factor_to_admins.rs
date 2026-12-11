// Ported from packages/Webkul/User/src/Providers/../Database/Migrations/2025_09_11_140301_add_two_factor_to_admins.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("admins", |table| {
            table.text("two_factor_secret").nullable().after("remember_token");
            table.boolean("two_factor_enabled").default(false).after("two_factor_secret");
            table.jsonb("two_factor_backup_codes").nullable().after("two_factor_enabled");
            table.timestamp("two_factor_verified_at").precision(0).nullable().after("two_factor_backup_codes");
        })
        .await?;

    Ok(())
}
