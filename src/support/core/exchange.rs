//! Port of `Webkul\Core\Helpers\Exchange`: the services that fetch the exchange rates of the
//! store's currencies against the base currency (`config('app.currency')`).

use laravel::config::Section;
use laravel::http::client;
use serde_json::{Value, json};

use super::config::{app_currency, is_truthy};
use super::repositories::{currencies, exchange_rates};
use crate::models::core::{Currency, CurrencyExchangeRate};

/// `config('services.exchange_api.{service}.key')`.
#[derive(Debug, Clone, Section)]
pub struct ExchangeApi {
    #[env("FIXER_API_KEY")]
    pub fixer_key: Option<String>,

    #[env("EXCHANGE_RATES_API_KEY")]
    pub exchange_rates_key: Option<String>,
}

/// `config('services.exchange_api.default')`.
const DEFAULT_SERVICE: &str = "exchange_rates";

/// `ExchangeRate::resolve()->updateRates()`: the configured service's rates stored for every
/// currency but the base currency.
pub async fn update_rates() -> laravel::Result<()> {
    let configured = config_data("general.exchange_rates.settings.default_service");
    let service = if is_truthy(&configured) {
        super::config::display(&configured)
    } else {
        DEFAULT_SERVICE.to_owned()
    };

    match service.as_str() {
        "exchange_rates" => update_from_exchange_rates().await,
        "fixer" => update_from_fixer().await,
        other => Err(laravel::Error::msg(format!(
            "Target class [services.exchange_api.{other}.class] does not exist."
        ))),
    }
}

/// `ExchangeRates::updateRates()`: every rate from one exchangerate-api.com request.
async fn update_from_exchange_rates() -> laravel::Result<()> {
    let base_currency = app_currency();
    let key = api_key(
        "general.exchange_rates.exchange_rates_api.api_key",
        laravel::config().section::<ExchangeApi>().exchange_rates_key.clone(),
    );

    let result: Value = client::get(format!(
        "https://v6.exchangerate-api.com/v6/{key}/latest/{base_currency}"
    ))
    .await?
    .json()?;

    if result["result"] != json!("success") {
        return Err(laravel::Error::msg(
            result["error-type"].as_str().unwrap_or("Unknown error").to_owned(),
        ));
    }

    for currency in currencies::all().await? {
        if currency.code == base_currency {
            continue;
        }

        let Some(rate) = result["conversion_rates"][&currency.code].as_f64() else {
            continue;
        };

        update_or_create_rate(&currency, rate).await?;
    }

    Ok(())
}

/// `FixerExchange::updateRates()`: one fixer.io request per currency.
async fn update_from_fixer() -> laravel::Result<()> {
    let base_currency = app_currency();
    let key = api_key(
        "general.exchange_rates.fixer.api_key",
        laravel::config().section::<ExchangeApi>().fixer_key.clone(),
    );
    let today = laravel::time::Dates::format(&laravel::now(), "%Y-%m-%d");

    for currency in currencies::all().await? {
        if currency.code == base_currency {
            continue;
        }

        let result: Value = client::get(format!("http://data.fixer.io/api/{today}"))
            .query([
                ("access_key", key.as_str()),
                ("base", base_currency.as_str()),
                ("symbols", currency.code.as_str()),
            ])
            .await?
            .json()?;

        if result.get("success").is_some_and(|success| !is_truthy(success)) {
            let message = result["error"]["info"]
                .as_str()
                .or_else(|| result["error"]["type"].as_str())
                .unwrap_or_default();

            return Err(laravel::Error::msg(message.to_owned()));
        }

        let rate = result["rates"][&currency.code].as_f64().unwrap_or_default();

        update_or_create_rate(&currency, rate).await?;
    }

    Ok(())
}

/// `getApiKey($coreConfigKey, $laravelConfigKey)`: the key the admin configured, else the
/// environment's.
fn api_key(core_config_key: &str, environment: Option<String>) -> String {
    let configured = config_data(core_config_key);

    if is_truthy(&configured) {
        return super::config::display(&configured);
    }

    environment.unwrap_or_default()
}

/// `updateOrCreateRate($currency, $rate)`.
async fn update_or_create_rate(currency: &Currency, rate: f64) -> laravel::Result<()> {
    let existing = CurrencyExchangeRate::query()
        .filter(CurrencyExchangeRate::target_currency.eq(currency.id))
        .first()
        .await?;

    match existing {
        Some(exchange_rate) => {
            exchange_rates::update(&json!({ "rate": rate }), exchange_rate.id).await?;
        }
        None => {
            exchange_rates::create(&json!({ "rate": rate, "target_currency": currency.id })).await?;
        }
    }

    Ok(())
}

fn config_data(field: &str) -> Value {
    super::try_current().map_or(Value::Null, |core| core.config_data(field))
}
