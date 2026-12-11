//! Helpers shared by the data migrations ported from Bagisto.

use laravel::db::{self, Condition, col, values};

/// Scope a `core_config` query to a channel and locale, where `None` matches NULL.
pub fn config_scope(channel: Option<&str>, locale: Option<&str>) -> Condition {
    let channel = match channel {
        Some(code) => col("channel_code").eq(code.to_owned()),
        None => col("channel_code").is_null(),
    };

    let locale = match locale {
        Some(code) => col("locale_code").eq(code.to_owned()),
        None => col("locale_code").is_null(),
    };

    channel & locale
}

/// Move a configuration value to a new code, letting values already stored under the new code win.
pub async fn relocate_config(from: &str, to: &str) -> laravel::Result<()> {
    #[derive(db::FromRow)]
    struct Scope {
        channel_code: Option<String>,
        locale_code: Option<String>,
    }

    let existing: Vec<Scope> = db::table("core_config")
        .select(["channel_code", "locale_code"])
        .filter(col("code").eq(to))
        .get()
        .await?;

    for row in existing {
        db::table("core_config")
            .filter(col("code").eq(from))
            .filter(config_scope(row.channel_code.as_deref(), row.locale_code.as_deref()))
            .delete()
            .await?;
    }

    db::table("core_config")
        .filter(col("code").eq(from))
        .update(values! { code: to })
        .await?;

    Ok(())
}
