// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2020_12_21_000200_create_channel_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("channel_translations", |table| {
            table.id();
            table.integer("channel_id").unsigned();
            table.string("locale");
            table.index("locale");
            table.string("name");
            table.text("description").nullable();
            table.text("home_page_content").nullable();
            table.text("footer_content").nullable();
            table.text("maintenance_mode_text").nullable();
            table.jsonb("home_seo").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.unique(["channel_id", "locale"]).name("channel_translations_channel_id_locale_unique");
            table.foreign(["channel_id"]).references("channels", ["id"]).name("channel_translations_channel_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
