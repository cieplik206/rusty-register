// Ported from packages/Webkul/Core/src/Database/Migrations/2026_08_27_000001_move_search_engine_config_codes.php
use laravel::db::{self, Transaction, col, values};

use crate::support::migrations::{config_scope, relocate_config};

const RELOCATED: [(&str, &str); 5] = [
    ("catalog.products.search.engine", "search_engines.general.settings.engine"),
    ("catalog.products.search.admin_mode", "search_engines.general.products.admin_mode"),
    ("catalog.products.search.storefront_mode", "search_engines.general.products.storefront_mode"),
    ("catalog.products.search.min_query_length", "search_engines.elastic.settings.min_query_length"),
    ("catalog.products.search.max_query_length", "search_engines.elastic.settings.max_query_length"),
];

const ENABLED: &str = "search_engines.general.settings.enabled";

const ENGINE: &str = "search_engines.general.settings.engine";

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (from, to) in RELOCATED {
        relocate_config(from, to).await?;
    }

    enable_where_an_external_engine_was_chosen().await
}

async fn enable_where_an_external_engine_was_chosen() -> laravel::Result<()> {
    #[derive(db::FromRow)]
    struct Scope {
        channel_code: Option<String>,
        locale_code: Option<String>,
    }

    let rows: Vec<Scope> = db::table("core_config")
        .select(["channel_code", "locale_code"])
        .filter(col("code").eq(ENGINE))
        .filter(col("value").ne("database"))
        .get()
        .await?;

    for row in rows {
        let exists = db::table("core_config")
            .filter(col("code").eq(ENABLED))
            .filter(config_scope(row.channel_code.as_deref(), row.locale_code.as_deref()))
            .exists()
            .await?;

        if exists {
            continue;
        }

        let now = laravel::now().timestamp();

        db::table("core_config")
            .insert(values! {
                code: ENABLED,
                value: "1",
                channel_code: row.channel_code.clone(),
                locale_code: row.locale_code.clone(),
                created_at: now,
                updated_at: now,
            })
            .await?;
    }

    Ok(())
}
