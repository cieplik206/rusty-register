// Ported from packages/Webkul/CartRule/src/Providers/../Database/Migrations/2019_05_13_024322_create_cart_rule_channels_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_rule_channels", |table| {
            table.integer("cart_rule_id").unsigned();
            table.integer("channel_id").unsigned();
            table.primary(["cart_rule_id", "channel_id"]).name("cart_rule_channels_cart_rule_id_channel_id_primary");
            table.foreign(["cart_rule_id"]).references("cart_rules", ["id"]).name("cart_rule_channels_cart_rule_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("cart_rule_channels_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
