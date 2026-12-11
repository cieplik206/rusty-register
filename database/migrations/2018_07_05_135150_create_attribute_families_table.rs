// Ported from packages/Webkul/Attribute/src/Providers/../Database/Migrations/2018_07_05_135150_create_attribute_families_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attribute_families", |table| {
            table.increments("id");
            table.string("code");
            table.string("name");
            table.boolean("status").default(false);
            table.boolean("is_user_defined").default(true);
        })
        .await?;

    Ok(())
}
