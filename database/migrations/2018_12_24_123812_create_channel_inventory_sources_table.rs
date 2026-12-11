// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_12_24_123812_create_channel_inventory_sources_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("channel_inventory_sources", |table| {
            table.integer("channel_id").unsigned();
            table.integer("inventory_source_id").unsigned();
            table.unique(["channel_id", "inventory_source_id"]).name("channel_inventory_source_unique");
            table.foreign(["channel_id"]).references("channels", ["id"]).name("channel_inventory_sources_channel_id_foreign").cascade_on_delete();
            table.foreign(["inventory_source_id"]).references("inventory_sources", ["id"]).name("channel_inventory_sources_inventory_source_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
