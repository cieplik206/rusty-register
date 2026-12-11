// Ported from packages/Webkul/Core/src/Database/Migrations/2026_10_05_000001_make_copyright_content_channel_based.php
use laravel::db::{self, Transaction, col, values};
use laravel::time::Timestamp;

use crate::support::migrations::config_scope;

const CODE: &str = "general.content.footer.copyright_content";

#[derive(db::FromRow)]
struct Row {
    id: i64,
    value: Option<String>,
    locale_code: Option<String>,
    created_at: Option<Timestamp>,
    updated_at: Option<Timestamp>,
}

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let channels: Vec<String> = db::table("channels").pluck("code").await?;

    let rows: Vec<Row> = db::table("core_config")
        .select(["id", "value", "locale_code", "created_at", "updated_at"])
        .filter(col("code").eq(CODE))
        .filter(col("channel_code").is_null())
        .get()
        .await?;

    for row in rows {
        for channel in &channels {
            let exists = db::table("core_config")
                .filter(col("code").eq(CODE))
                .filter(config_scope(Some(channel), row.locale_code.as_deref()))
                .exists()
                .await?;

            if exists {
                continue;
            }

            db::table("core_config")
                .insert(values! {
                    code: CODE,
                    value: row.value.clone(),
                    channel_code: channel.clone(),
                    locale_code: row.locale_code.clone(),
                    created_at: row.created_at,
                    updated_at: row.updated_at,
                })
                .await?;
        }

        db::table("core_config").filter(col("id").eq(row.id)).delete().await?;
    }

    Ok(())
}
