// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_07_20_064849_create_channels_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("channels", |table| {
            table.increments("id");
            table.string("code");
            table.string("timezone").nullable();
            table.string("theme").nullable();
            table.string("hostname").nullable();
            table.string("logo").nullable();
            table.string("favicon").nullable();
            table.jsonb("home_seo").nullable();
            table.boolean("is_maintenance_on").default(false);
            table.text("allowed_ips").nullable();
            table.integer("root_category_id").unsigned().nullable();
            table.integer("default_locale_id").unsigned();
            table.integer("base_currency_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["root_category_id"]).references("categories", ["id"]).name("channels_root_category_id_foreign").null_on_delete();
            table.foreign(["default_locale_id"]).references("locales", ["id"]).name("channels_default_locale_id_foreign");
            table.foreign(["base_currency_id"]).references("currencies", ["id"]).name("channels_base_currency_id_foreign");
        })
        .await?;

    tx.schema()
        .create("channel_locales", |table| {
            table.integer("channel_id").unsigned();
            table.integer("locale_id").unsigned();
            table.primary(["channel_id", "locale_id"]).name("channel_locales_channel_id_locale_id_primary");
            table.foreign(["channel_id"]).references("channels", ["id"]).name("channel_locales_channel_id_foreign").cascade_on_delete();
            table.foreign(["locale_id"]).references("locales", ["id"]).name("channel_locales_locale_id_foreign").cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("channel_currencies", |table| {
            table.integer("channel_id").unsigned();
            table.integer("currency_id").unsigned();
            table.primary(["channel_id", "currency_id"]).name("channel_currencies_channel_id_currency_id_primary");
            table.foreign(["channel_id"]).references("channels", ["id"]).name("channel_currencies_channel_id_foreign").cascade_on_delete();
            table.foreign(["currency_id"]).references("currencies", ["id"]).name("channel_currencies_currency_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
