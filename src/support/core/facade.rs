//! The rest of `Webkul\Core\Core`: currencies, price formatting and currency conversion.

use super::Core;
use super::currency_formatter::format_currency;
use crate::models::core::{Currency, CurrencyExchangeRate};

/// The largest upload the server accepts: the framework's `LimitUploads` default of 16 MB.
pub const MAX_UPLOAD_BYTES: u64 = 16 * 1024 * 1024;

impl Core {
    /// `getBaseCurrencyCode()`.
    pub fn base_currency_code(&self) -> String {
        self.base_currency()
            .map(|currency| currency.code.clone())
            .unwrap_or_default()
    }

    /// `getCurrentCurrencyCode()`.
    pub fn current_currency_code(&self) -> String {
        self.current_currency()
            .map(|currency| currency.code.clone())
            .unwrap_or_default()
    }

    /// `getExchangeRate($targetCurrencyId)`.
    pub fn exchange_rate(&self, target_currency_id: u32) -> Option<&CurrencyExchangeRate> {
        self.store()
            .exchange_rates
            .iter()
            .find(|rate| rate.target_currency == target_currency_id)
    }

    /// `convertPrice($amount, $targetCurrencyCode)`: the amount in the target (else the current)
    /// currency, at its exchange rate.
    pub async fn convert_price(&self, amount: f64, target_currency_code: Option<&str>) -> laravel::Result<f64> {
        let Some(target_currency_id) = self.target_currency_id(target_currency_code).await? else {
            return Ok(amount);
        };

        match exchange_rate(target_currency_id).await? {
            Some(rate) => Ok(amount * rate),
            None => Ok(amount),
        }
    }

    /// [`Core::convert_price`] over the snapshot's exchange rates, for templates.
    pub fn convert_price_now(&self, amount: f64, target_currency_code: Option<&str>) -> f64 {
        let Some(target) = self.target_currency(target_currency_code) else {
            return amount;
        };

        match self.exchange_rate(target.id) {
            Some(rate) => amount * decimal_to_f64(&rate.rate),
            None => amount,
        }
    }

    /// `convertToBasePrice($amount, $targetCurrencyCode)`.
    pub async fn convert_to_base_price(&self, amount: f64, target_currency_code: Option<&str>) -> laravel::Result<f64> {
        let Some(target_currency_id) = self.target_currency_id(target_currency_code).await? else {
            return Ok(amount);
        };

        match exchange_rate(target_currency_id).await? {
            Some(rate) if rate != 0.0 => Ok(amount / rate),
            _ => Ok(amount),
        }
    }

    /// The currency `convertPrice` converts into: the named one, read from the database, else the
    /// current one.
    async fn target_currency_id(&self, target_currency_code: Option<&str>) -> laravel::Result<Option<u32>> {
        match target_currency_code.filter(|code| !code.is_empty()) {
            None => Ok(self.current_currency().map(|currency| currency.id)),
            Some(code) => Ok(Currency::query()
                .filter(Currency::code.eq(code))
                .first()
                .await?
                .map(|currency| currency.id)),
        }
    }

    /// [`Core::convert_to_base_price`] over the snapshot's exchange rates, for templates.
    pub fn convert_to_base_price_now(&self, amount: f64, target_currency_code: Option<&str>) -> f64 {
        let Some(target) = self.target_currency(target_currency_code) else {
            return amount;
        };

        match self.exchange_rate(target.id).map(|rate| decimal_to_f64(&rate.rate)) {
            Some(rate) if rate != 0.0 => amount / rate,
            _ => amount,
        }
    }

    /// `currency($amount)`: the base amount converted and formatted in the current currency.
    pub async fn currency(&self, amount: f64) -> laravel::Result<String> {
        Ok(self.format_price(Some(self.convert_price(amount, None).await?), None))
    }

    /// [`Core::currency`] over the snapshot's exchange rates, for templates.
    pub fn currency_now(&self, amount: f64) -> String {
        self.format_price(Some(self.convert_price_now(amount, None)), None)
    }

    /// `formatPrice($price, $currencyCode)`: the price in the named (else the current) currency,
    /// its symbol (or code) placed by its position, or by the locale formatter without one.
    pub fn format_price(&self, price: Option<f64>, currency_code: Option<&str>) -> String {
        let currency = match currency_code.filter(|code| !code.is_empty()) {
            Some(code) => self.currency_by_code(code),
            None => self.current_currency(),
        };

        format_with(price.unwrap_or_default(), currency)
    }

    /// `formatBasePrice($price)`: the price in the base currency.
    pub fn format_base_price(&self, price: Option<f64>) -> String {
        format_with(price.unwrap_or_default(), self.base_currency())
    }

    /// `getMaxUploadSize()`: the largest upload the server accepts, in kilobytes.
    pub fn max_upload_size(&self) -> u64 {
        MAX_UPLOAD_BYTES / 1024
    }

    fn target_currency(&self, code: Option<&str>) -> Option<&Currency> {
        match code.filter(|code| !code.is_empty()) {
            Some(code) => self.currency_by_code(code),
            None => self.current_currency(),
        }
    }
}

/// `getExchangeRate($targetCurrencyId)->rate`: the rate of the currency's exchange rate row.
async fn exchange_rate(target_currency_id: u32) -> laravel::Result<Option<f64>> {
    Ok(CurrencyExchangeRate::query()
        .filter(CurrencyExchangeRate::target_currency.eq(target_currency_id))
        .first()
        .await?
        .map(|exchange_rate| exchange_rate.rate.to_f64().unwrap_or_default()))
}

/// `formatCurrency()` needs a currency; PHP fails without one, the port prints the bare number.
fn format_with(price: f64, currency: Option<&Currency>) -> String {
    match currency {
        Some(currency) => format_currency(price, currency),
        None => crate::support::php::number_format(price, 2, ".", ","),
    }
}

fn decimal_to_f64(value: &laravel::numeric::Decimal) -> f64 {
    value.to_string().parse().unwrap_or_default()
}
