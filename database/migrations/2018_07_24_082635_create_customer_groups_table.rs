// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2018_07_24_082635_create_customer_groups_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customer_groups", |table| {
            table.increments("id");
            table.string("code");
            table.unique("code");
            table.string("name");
            table.boolean("is_user_defined").default(true);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
