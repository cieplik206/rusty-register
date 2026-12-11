//! Port of `Webkul\Core\Repositories\ExchangeRateRepository`.

use serde_json::Value;

use crate::models::core::CurrencyExchangeRate;

/// The PHP class the repository's events and cache are named by.
pub const REPOSITORY: &str = "Webkul\\Core\\Repositories\\ExchangeRateRepository";

const TABLE: &str = "currency_exchange_rates";

/// `CurrencyExchangeRate::$fillable`.
const FILLABLE: [&str; 2] = ["target_currency", "rate"];

/// `ExchangeRateRepository::create($data)`.
pub async fn create(data: &Value) -> laravel::Result<CurrencyExchangeRate> {
    let id = super::create_row(REPOSITORY, TABLE, &FILLABLE, data).await?;

    CurrencyExchangeRate::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}

/// `ExchangeRateRepository::update($data, $id)`.
pub async fn update(data: &Value, id: u32) -> laravel::Result<CurrencyExchangeRate> {
    CurrencyExchangeRate::find_or_fail(id).await?;

    super::update_row(REPOSITORY, TABLE, &FILLABLE, data, u64::from(id)).await?;

    CurrencyExchangeRate::find_or_fail(id).await
}

/// `ExchangeRateRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    CurrencyExchangeRate::find_or_fail(id).await?;

    super::delete_row(REPOSITORY, TABLE, u64::from(id)).await
}
