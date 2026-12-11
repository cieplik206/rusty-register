// Ported from packages/Webkul/Sitemap/src/Providers/../Database/Migrations/2026_07_03_170000_create_sitemap_channels_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sitemap_channels", |table| {
            table.integer("sitemap_id").unsigned();
            table.integer("channel_id").unsigned();
            table.unique(["sitemap_id", "channel_id"]).name("sitemap_channels_sitemap_id_channel_id_unique");
            table.foreign(["sitemap_id"]).references("sitemaps", ["id"]).name("sitemap_channels_sitemap_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("sitemap_channels_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
