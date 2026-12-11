//! Port of `Webkul\Installer\Http\Controllers\InstallerController`.

use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::installer::environment_manager::{self, get_env_variable, php_string};
use crate::installer::{database_manager, server_requirements};
use crate::seeders::InstallParameters;
use crate::support::core::{supported_currencies, supported_locales};
use crate::support::{php, routes, translator};

/// `InstallerController::index`: the installer, with the server requirements; a `locale` query
/// parameter (which `installer_locale` has remembered) redirects to the page without it.
pub async fn index(request: Request) -> laravel::Result<Response> {
    let php_version = server_requirements::check_php_version();

    let requirements = server_requirements::validate();

    let has_locale = request
        .full_url()
        .split_once('?')
        .is_some_and(|(_, query)| routes::parse_query(query).contains_key("locale"));

    if has_locale {
        return Ok(routes::redirect("installer.index")?.into_response());
    }

    let locale = translator::locale();

    // The page's `@php` block: the supported locales and currencies by code, with the suffix of
    // their label's translation key, and the timezones to choose from.
    let locales: Map<String, Value> = supported_locales::ALL
        .iter()
        .map(|locale| (locale.code.to_owned(), json!(locale.name)))
        .collect();

    let currencies: Map<String, Value> = supported_currencies::ALL
        .iter()
        .map(|currency| (currency.code.to_owned(), json!(currency.name)))
        .collect();

    Ok(view(
        "installer.installer.index",
        json!({
            "requirements": requirements,
            "phpVersion": php_version,
            "direction": supported_locales::direction(&locale),
            "locales": locales,
            "currencies": currencies,
            "timezones": timezones(),
            "currentTimezone": php::timezone(),
        }),
    )
    .into_response())
}

/// `InstallerController::runMigration`: write the database details into the `.env`, connect to
/// the database they name, and migrate it from scratch.
pub async fn run_migration(request: Request) -> laravel::Result<Response> {
    abort_if_installed().await?;

    let input: Map<String, Value> = request.json().unwrap_or_default();

    environment_manager::generate_env(&input).await?;

    // Shown on the connection field, before any table is touched.
    if let Err(error) = environment_manager::load_env_configs() {
        let message = error.to_string();

        return Ok(json_response(
            json!({ "message": message, "errors": { "db_connection": [message] } }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ));
    }

    if !database_manager::check_database_connection().await {
        return Ok(json_response(
            json!({ "migrated": false }),
            StatusCode::INTERNAL_SERVER_ERROR,
        ));
    }

    Ok(if database_manager::migrate_fresh().await {
        json_response(json!({ "migrated": true }), StatusCode::OK)
    } else {
        json_response(json!({ "migrated": false }), StatusCode::INTERNAL_SERVER_ERROR)
    })
}

/// `InstallerController::runSeeder`: write the application details into the `.env` and seed the
/// store with the chosen locales and currencies.
///
/// Bagisto passes the default locale as `default_locales`, a key no seeder reads, so the seeders
/// fall back to `config('app.locale')`: the locale the installer is shown in.
pub async fn run_seeder(request: Request) -> laravel::Result<Response> {
    abort_if_installed().await?;

    let input: Map<String, Value> = request.json().unwrap_or_default();

    let selected_parameters = input.get("selectedParameters").cloned().unwrap_or(Value::Null);

    let all_parameters = match input.get("allParameters") {
        Some(Value::Object(parameters)) => parameters.clone(),
        _ => Map::new(),
    };

    let app_locale = given(&all_parameters, "app_locale");

    let app_currency = given(&all_parameters, "app_currency");

    let allowed_locales = unique(
        std::iter::once(app_locale.clone().unwrap_or_else(|| "en".to_owned()))
            .chain(strings(&selected_parameters["allowed_locales"], "allowed_locales")?),
    );

    let allowed_currencies = unique(
        std::iter::once(app_currency.clone().unwrap_or_else(|| "USD".to_owned())).chain(strings(
            &selected_parameters["allowed_currencies"],
            "allowed_currencies",
        )?),
    );

    // `config('app.currency')` as this request started, before the `.env` is rewritten.
    let config_currency = app_currency_config();

    if environment_manager::update_env_variables(&all_parameters).await? {
        let params = InstallParameters {
            default_locale: translator::locale(),
            allowed_locales,
            default_currency: app_currency.unwrap_or(config_currency),
            allowed_currencies,
            admin: Default::default(),
        };

        let is_seeded = database_manager::seed(&params).await;

        // `storageLink()`: the public disk is served without a link. `optimizeClear()`:
        let _ = crate::installer::artisan::run(&["cache:clear"]).await;

        return Ok(if is_seeded {
            json_response(json!({ "seeded": true }), StatusCode::OK)
        } else {
            json_response(json!({ "seeded": false }), StatusCode::INTERNAL_SERVER_ERROR)
        });
    }

    Ok(json_response(
        json!({ "seeded": false }),
        StatusCode::INTERNAL_SERVER_ERROR,
    ))
}

/// `InstallerController::seedSampleProducts`: the sample catalog in the installer's locale and
/// the application currency, and the chosen ones.
pub async fn seed_sample_products(request: Request) -> laravel::Result<Response> {
    abort_if_installed().await?;

    let input: Map<String, Value> = request.json().unwrap_or_default();

    let default_locale = translator::locale();

    let allowed_locales =
        unique(std::iter::once(default_locale.clone()).chain(php_array(input.get("selectedLocales"))));

    let default_currency = app_currency_config();

    let allowed_currencies =
        unique(std::iter::once(default_currency.clone()).chain(php_array(input.get("selectedCurrencies"))));

    let is_seeded = database_manager::seed_sample_products(&InstallParameters {
        default_locale,
        allowed_locales,
        default_currency,
        allowed_currencies,
        admin: Default::default(),
    })
    .await;

    Ok(if is_seeded {
        json_response(json!({ "sample_products_seeded": true }), StatusCode::OK)
    } else {
        json_response(
            json!({ "sample_products_seeded": false }),
            StatusCode::INTERNAL_SERVER_ERROR,
        )
    })
}

/// The administrator `createAdminUser` validates.
#[laravel::input]
#[validate(anyone)]
pub struct AdminUser {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, min_length(6), confirmed)]
    password: String,
}

/// `InstallerController::createAdminUser`.
pub async fn create_admin_user(request: Request) -> laravel::Result<Response> {
    abort_if_installed().await?;

    let admin: AdminUser = request.validate().await?;

    Ok(
        if database_manager::create_admin_user(Some(admin.name), Some(admin.email), Some(admin.password)).await {
            json_response(json!({ "admin_user_created": true }), StatusCode::OK)
        } else {
            json_response(
                json!({ "admin_user_created": false }),
                StatusCode::INTERNAL_SERVER_ERROR,
            )
        },
    )
}

/// `abortIfInstalled()`.
async fn abort_if_installed() -> laravel::Result<()> {
    laravel::abort_if(database_manager::is_installed().await, 403)
}

fn json_response(body: Value, status: StatusCode) -> Response {
    (status, Json(body)).into_response()
}

/// `config('app.currency')`: the `.env`'s `APP_CURRENCY`, read as each request starts.
fn app_currency_config() -> String {
    get_env_variable("APP_CURRENCY", None).unwrap_or_else(crate::support::core::config::app_currency)
}

/// `$parameters[$key] ?? null`, as a string.
fn given(parameters: &Map<String, Value>, key: &str) -> Option<String> {
    parameters
        .get(key)
        .filter(|value| !value.is_null())
        .map(|value| php_string(Some(value)))
}

/// An array `array_merge()` is given, failing like PHP's `TypeError` for anything else.
fn strings(value: &Value, key: &str) -> laravel::Result<Vec<String>> {
    match value {
        Value::Array(items) => Ok(items.iter().map(|item| php_string(Some(item))).collect()),
        Value::Object(items) => Ok(items.values().map(|item| php_string(Some(item))).collect()),
        _ => Err(laravel::Error::msg(format!(
            "array_merge(): Argument #2 must be of type array, `{key}` given"
        ))),
    }
}

/// `(array) $value`: a list as it is, `null` as empty, anything else as a one-item list.
fn php_array(value: Option<&Value>) -> Vec<String> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().map(|item| php_string(Some(item))).collect(),
        Some(Value::Object(items)) => items.values().map(|item| php_string(Some(item))).collect(),
        Some(other) => vec![php_string(Some(other))],
    }
}

/// `array_values(array_unique(..))`.
fn unique(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();

    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }

    unique
}

/// `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`: the region timezones and `UTC`, sorted.
fn timezones() -> Vec<String> {
    const REGIONS: [&str; 10] = [
        "Africa/",
        "America/",
        "Antarctica/",
        "Arctic/",
        "Asia/",
        "Atlantic/",
        "Australia/",
        "Europe/",
        "Indian/",
        "Pacific/",
    ];

    let mut timezones: Vec<String> = laravel::time::tz::db()
        .available()
        .map(|name| name.to_string())
        .filter(|name| name == "UTC" || REGIONS.iter().any(|region| name.starts_with(region)))
        .collect();

    timezones.sort();
    timezones.dedup();

    timezones
}
