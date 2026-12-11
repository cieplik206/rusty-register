// Ported from packages/Webkul/Theme/src/Providers/../Database/Migrations/2023_07_10_184256_create_theme_customizations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("theme_customizations", |table| {
            table.increments("id");
            table.string("type");
            table.string("name");
            table.integer("sort_order");
            table.boolean("status").default(false);
            table.integer("channel_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("theme_customizations_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
