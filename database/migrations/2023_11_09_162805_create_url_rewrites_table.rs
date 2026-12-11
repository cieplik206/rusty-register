// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2023_11_09_162805_create_url_rewrites_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("url_rewrites", |table| {
            table.increments("id");
            table.string("entity_type");
            table.string("request_path");
            table.string("target_path");
            table.string("redirect_type").nullable();
            table.string("locale");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
