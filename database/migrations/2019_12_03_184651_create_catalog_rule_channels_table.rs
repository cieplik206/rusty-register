// Ported from packages/Webkul/CatalogRule/src/Providers/../Database/Migrations/2019_12_03_184651_create_catalog_rule_channels_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("catalog_rule_channels", |table| {
            table.integer("catalog_rule_id").unsigned();
            table.integer("channel_id").unsigned();
            table.primary(["catalog_rule_id", "channel_id"]).name("catalog_rule_channels_catalog_rule_id_channel_id_primary");
            table.foreign(["catalog_rule_id"]).references("catalog_rules", ["id"]).name("catalog_rule_channels_catalog_rule_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("catalog_rule_channels_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
