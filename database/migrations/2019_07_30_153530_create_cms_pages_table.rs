// Ported from packages/Webkul/CMS/src/Providers/../Database/Migrations/2019_07_30_153530_create_cms_pages_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cms_pages", |table| {
            table.increments("id");
            table.string("layout").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
