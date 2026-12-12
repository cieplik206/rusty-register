// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

use app::models::core::{Channel, CoreConfig, Currency, Locale};
use app::support::core;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn seed_store() -> laravel::Result<(Channel, Channel)> {
    let default = Channel::first_where(Channel::code.eq("default"))
        .await?
        .expect("the installer seeds the default channel");
    let fr = create!(Locale {
        code: "fr",
        name: "French"
    })
    .await?;
    let usd = Currency::first_where(Currency::code.eq("USD"))
        .await?
        .expect("the installer seeds USD");
    let second = create!(Channel {
        code: "second",
        hostname: Some("http://shop.test".to_owned()),
        default_locale_id: fr.id,
        base_currency_id: usd.id
    })
    .await?;
    db::table("channel_locales")
        .insert(values! { channel_id: second.id, locale_id: fr.id })
        .await?;
    Ok((default, second))
}

#[laravel::test]
async fn the_current_channel_matches_the_application_host(_app: Application) -> laravel::Result<()> {
    seed_store().await?;

    let core = core::load().await?;

    assert_eq!(core.current_channel_code(), Some("default"));
    assert_eq!(core.default_channel_code(), Some("default"));
    assert_eq!(core.current_locale().map(|locale| locale.code.as_str()), Some("en"));
    assert_eq!(core.base_currency().map(|currency| currency.code.as_str()), Some("USD"));
    Ok(())
}

#[laravel::test]
async fn config_data_reads_scoped_rows_and_falls_back_to_defaults(_app: Application) -> laravel::Result<()> {
    seed_store().await?;
    create!(CoreConfig {
        code: "general.general.locale_options.weight_unit",
        value: "lbs",
        channel_code: Some("default".to_owned())
    })
    .await?;
    create!(CoreConfig {
        code: "general.general.locale_options.weight_unit",
        value: "kgs",
        channel_code: Some("second".to_owned())
    })
    .await?;

    let core = core::load().await?;

    assert_eq!(core.config_data("general.general.locale_options.weight_unit"), "lbs");
    assert_eq!(
        core.config_data_in("general.general.locale_options.weight_unit", Some("second"), None),
        "kgs"
    );
    assert_eq!(core.config_data("sales.carriers.flatrate.title"), "Flat Rate");
    // The core ships no payment method, so no method has a default title of its own.
    assert_eq!(
        core.config_data("sales.payment_methods.cashondelivery.title"),
        serde_json::Value::Null
    );
    assert_eq!(
        core.config_data("catalog.products.storefront.mode"),
        serde_json::Value::Null
    );
    assert_eq!(
        core.config_data("general.general.locale_options.weight_unit"),
        core.config_data_in("general.general.locale_options.weight_unit", None, Some("fr"))
    );
    Ok(())
}

#[laravel::test]
async fn resolve_locale_code_uses_the_channel_default_for_unknown_locales(_app: Application) -> laravel::Result<()> {
    let (_, second) = seed_store().await?;

    let core = core::load().await?;

    assert_eq!(core.resolve_locale_code(&second, "fr"), "fr");
    assert_eq!(core.resolve_locale_code(&second, "en"), "fr");
    Ok(())
}
