// Ported from packages/Webkul/CMS/src/Providers/../Database/Migrations/2020_01_15_130209_create_cms_page_channels_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cms_page_channels", |table| {
            table.integer("cms_page_id").unsigned();
            table.integer("channel_id").unsigned();
            table.unique(["cms_page_id", "channel_id"]).name("cms_page_channels_cms_page_id_channel_id_unique");
            table.foreign(["cms_page_id"]).references("cms_pages", ["id"]).name("cms_page_channels_cms_page_id_foreign").cascade_on_delete();
            table.foreign(["channel_id"]).references("channels", ["id"]).name("cms_page_channels_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
