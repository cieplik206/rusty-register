//! `ChannelTableSeeder`: the default channel with its translations, currencies, locales, and inventory source.

use laravel::db::{self, values};
use serde_json::json;

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    for table in [
        "channels",
        "channel_translations",
        "channel_currencies",
        "channel_locales",
        "channel_inventory_sources",
    ] {
        db::table(table).delete().await?;
    }

    let now = laravel::now();

    db::table("channels")
        .insert(values! {
            id: 1,
            code: "default",
            theme: "default",
            hostname: &laravel::config().app.url,
            root_category_id: 1,
            default_locale_id: 1,
            base_currency_id: 1,
            created_at: &now,
            updated_at: &now,
        })
        .await?;

    for locale in &params.allowed_locales {
        db::table("channel_translations")
            .insert(values! {
                channel_id: 1,
                locale: locale,
                name: trans("core.channels.name", locale),
                home_seo: json!({
                    "meta_title": trans("core.channels.meta-title", locale),
                    "meta_description": trans("core.channels.meta-description", locale),
                    "meta_keywords": trans("core.channels.meta-keywords", locale),
                }),
            })
            .await?;
    }

    let currency_ids: Vec<i64> = db::table("currencies").order_by("id").pluck("id").await?;

    for currency_id in currency_ids {
        db::table("channel_currencies")
            .insert(values! { channel_id: 1, currency_id: currency_id })
            .await?;
    }

    let locale_ids: Vec<i64> = db::table("locales").order_by("id").pluck("id").await?;

    for locale_id in locale_ids {
        db::table("channel_locales")
            .insert(values! { channel_id: 1, locale_id: locale_id })
            .await?;
    }

    db::table("channel_inventory_sources")
        .insert(values! { channel_id: 1, inventory_source_id: 1 })
        .await?;

    sync_sequences(&["channels"]).await
}
