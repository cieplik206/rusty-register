// Ported from packages/Webkul/User/src/Providers/../Database/Migrations/2018_06_12_111907_create_admins_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("admins", |table| {
            table.increments("id");
            table.string("name");
            table.string("email");
            table.unique("email");
            table.string("password").nullable();
            table.string("api_token").length(80).nullable();
            table.unique("api_token");
            table.boolean("status").default(false);
            table.integer("role_id").unsigned();
            table.string("image").nullable();
            table.string("remember_token").length(100).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
