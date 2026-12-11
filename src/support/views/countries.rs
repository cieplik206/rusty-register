//! The countries the address views read: `core()->countries()`,
//! `core()->groupedStatesByCountries()` and `core()->countryName($code)`, which
//! `Core::load_countries` loads. They read the database, which templates can't, so a handler loads
//! them before rendering.

use minijinja::value::Value;
use minijinja::{Error, ErrorKind};
use serde_json::{Map, json};

use crate::models::core::{Country, CountryTranslation};
use crate::support::core::{self, Core};
use crate::support::translator;

/// The `Core::view_data` key the countries' names are kept under.
pub(crate) const COUNTRY_NAMES: &str = "countryName";

/// Loads the countries, their states and their names in the current locale for the views.
pub async fn share_countries() -> laravel::Result<()> {
    core::load().await?.load_countries().await
}

/// Every country's name by code, as `$country->name` of the Translatable model reads it: the
/// current locale's, else the fallback locale's when that one is empty.
pub(crate) async fn country_names() -> laravel::Result<serde_json::Value> {
    let locale = translator::locale();
    let fallback = translator::fallback_locale();

    let countries = Country::query().order_by(Country::id).get().await?;
    let translations = CountryTranslation::query()
        .filter(CountryTranslation::locale.is_in([locale.clone(), fallback.clone()]))
        .get()
        .await?;

    let translated = |country: &Country, locale: &str| {
        translations
            .iter()
            .find(|translation| translation.country_id == country.id && translation.locale == locale)
            .and_then(|translation| translation.name.clone())
    };

    let mut names = Map::new();
    for country in &countries {
        let current = translated(country, &locale);
        let name = match current {
            Some(name) if !name.is_empty() => Some(name),
            current => translated(country, &fallback).or(current),
        };
        names.insert(country.code.clone(), json!(name));
    }

    Ok(serde_json::Value::Object(names))
}

/// `countryName($code)`: the country's name, empty for no such country.
pub fn country_name(core: &Core, code: &str) -> Result<Value, Error> {
    let names = core.view_data(COUNTRY_NAMES).ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            "core()->countryName() needs the handler to call core().load_countries() first",
        )
    })?;

    Ok(match names.get(code) {
        Some(serde_json::Value::String(name)) => Value::from(name.clone()),
        Some(_) => Value::from(()),
        None => Value::from(""),
    })
}
