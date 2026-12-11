//! `LocalesTableSeeder`: the allowed locales, named in the default locale, with their flag logos.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, store_image, sync_sequences, trans};

/// The locales written right to left (`Webkul\Core\Helpers\SupportedLocales`).
const RTL_LOCALES: [&str; 3] = ["ar", "fa", "he"];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("channels").delete().await?;
    db::table("locales").delete().await?;

    for (id, locale) in (1..).zip(&params.allowed_locales) {
        let logo_path = store_image("locales", &format!("locales/{locale}.png"), None).await?;

        db::table("locales")
            .insert(values! {
                id: id,
                code: locale,
                name: trans(&format!("core.locales.{locale}"), &params.default_locale),
                direction: direction(locale),
                logo_path: logo_path,
            })
            .await?;
    }

    sync_sequences(&["locales"]).await
}

fn direction(locale: &str) -> &'static str {
    if RTL_LOCALES.contains(&locale) { "rtl" } else { "ltr" }
}
