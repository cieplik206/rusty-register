// Ported from packages/Webkul/User/src/Providers/../Database/Migrations/2018_06_13_055341_create_roles_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.increments("id");
            table.string("name");
            table.string("description").nullable();
            table.string("permission_type");
            table.jsonb("permissions").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
