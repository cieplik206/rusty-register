// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

use app::seeders::{InstallParameters, install};
use laravel::db;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_default_seeder_installs_an_english_store_in_dollars(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    install(&InstallParameters::default()).await?;

    app.assert_database_count("attributes", 30).await;
    app.assert_database_count("attribute_translations", 30).await;
    app.assert_database_count("countries", 254).await;
    app.assert_database_count("country_states", 586).await;
    app.assert_database_count("core_config", 21).await;
    app.assert_database_count("theme_section_translations", 8).await;
    app.assert_database_has(
        "locales",
        json!({ "id": 1, "code": "en", "name": "English", "direction": "ltr" }),
    )
    .await;
    app.assert_database_has(
        "currencies",
        json!({ "id": 1, "code": "USD", "symbol": "$", "decimal": 2 }),
    )
    .await;
    app.assert_database_has(
        "channels",
        json!({ "id": 1, "code": "default", "hostname": "http://localhost" }),
    )
    .await;
    app.assert_database_has(
        "admins",
        json!({ "id": 1, "name": "Admin", "email": "admin@example.com", "role_id": 1 }),
    )
    .await;

    let logo: Option<String> = db::table("locales").value("logo_path").await?;
    disk.assert_exists(&logo.expect("the English flag is bundled")).await;

    Ok(())
}

#[laravel::test]
async fn install_seeds_every_allowed_locale_and_currency(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;

    let params = InstallParameters {
        allowed_locales: vec!["fr".to_owned(), "en".to_owned()],
        allowed_currencies: vec!["EUR".to_owned(), "USD".to_owned()],
        ..InstallParameters::new("fr", "EUR")
    };

    install(&params).await?;

    app.assert_database_has("locales", json!({ "id": 1, "code": "fr", "name": "Français" }))
        .await;
    app.assert_database_has("locales", json!({ "id": 2, "code": "en", "name": "Anglais" }))
        .await;
    app.assert_database_has(
        "currencies",
        json!({ "id": 1, "code": "EUR", "name": "Euro", "symbol": "€" }),
    )
    .await;
    app.assert_database_has("currencies", json!({ "id": 2, "code": "USD", "symbol": "$" }))
        .await;
    app.assert_database_has("channel_translations", json!({ "locale": "fr", "name": "Défaut" }))
        .await;
    app.assert_database_count("channel_locales", 2).await;
    app.assert_database_count("channel_currencies", 2).await;
    app.assert_database_count("attribute_translations", 60).await;
    app.assert_database_count("cms_page_translations", 20).await;

    Ok(())
}
