// Ported from packages/Webkul/DataGrid/src/Providers/../Database/Migrations/2024_05_10_152848_create_saved_filters_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("datagrid_saved_filters", |table| {
            table.id();
            table.integer("user_id").unsigned();
            table.string("name");
            table.string("src");
            table.jsonb("applied");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.unique(["user_id", "name", "src"]).name("datagrid_saved_filters_user_id_name_src_unique");
        })
        .await?;

    Ok(())
}
