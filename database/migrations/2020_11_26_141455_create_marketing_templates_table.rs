// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2020_11_26_141455_create_marketing_templates_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("marketing_templates", |table| {
            table.increments("id");
            table.string("name");
            table.string("status");
            table.text("content");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
