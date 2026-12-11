// Ported from packages/Webkul/Omnibus/src/Providers/../Database/Migrations/2026_03_23_104335_create_product_omnibus_prices_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_omnibus_prices", |table| {
            table.id();
            table.integer("product_id").unsigned();
            table.integer("channel_id").unsigned();
            table.string("currency_code").length(3);
            table.decimal("price", 12, 4);
            table.timestamp("recorded_at").precision(0);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_omnibus_prices_product_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("product_omnibus_prices_channel_id_foreign").cascade_on_delete();
            table.index(["product_id", "channel_id", "currency_code", "recorded_at"]).name("omnibus_lookup_index");
        })
        .await?;

    Ok(())
}
