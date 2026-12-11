//! `CurrencyTableSeeder`: the allowed currencies, named in the default locale.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

/// Symbol and minor units of every currency Bagisto ships (`Webkul\Core\Helpers\SupportedCurrencies`).
const CURRENCIES: [(&str, &str, i32); 73] = [
    ("AED", "د.إ", 2),
    ("ARS", "$", 2),
    ("AUD", "A$", 2),
    ("BDT", "৳", 2),
    ("BHD", ".د.ب", 3),
    ("BIF", "FBu", 0),
    ("BRL", "R$", 2),
    ("CAD", "C$", 2),
    ("CDF", "FC", 2),
    ("CHF", "CHF", 2),
    ("CLP", "$", 0),
    ("CNY", "¥", 2),
    ("COP", "$", 2),
    ("CZK", "Kč", 2),
    ("DKK", "kr", 2),
    ("DZD", "د.ج", 2),
    ("EGP", "E£", 2),
    ("EUR", "€", 2),
    ("FJD", "FJ$", 2),
    ("GBP", "£", 2),
    ("HKD", "HK$", 2),
    ("HUF", "Ft", 2),
    ("IDR", "Rp", 2),
    ("ILS", "₪", 2),
    ("INR", "₹", 2),
    ("JOD", "د.ا", 3),
    ("JPY", "¥", 0),
    ("KES", "Ksh", 2),
    ("KRW", "₩", 0),
    ("KWD", "د.ك", 3),
    ("KZT", "₸", 2),
    ("LBP", "ل.ل", 2),
    ("LKR", "₨", 2),
    ("LYD", "ل.د", 3),
    ("MAD", "د.م.", 2),
    ("MUR", "₨", 2),
    ("MXN", "$", 2),
    ("MYR", "RM", 2),
    ("NGN", "₦", 2),
    ("NOK", "kr", 2),
    ("NPR", "₨", 2),
    ("NZD", "NZ$", 2),
    ("OMR", "﷼", 3),
    ("PAB", "B/.", 2),
    ("PEN", "S/", 2),
    ("PHP", "₱", 2),
    ("PKR", "₨", 2),
    ("PLN", "zł", 2),
    ("PYG", "₲", 0),
    ("QAR", "﷼", 2),
    ("RON", "lei", 2),
    ("RUB", "₽", 2),
    ("RWF", "RF", 0),
    ("SAR", "﷼", 2),
    ("SEK", "kr", 2),
    ("SGD", "S$", 2),
    ("SOS", "S", 2),
    ("SSP", "£", 2),
    ("THB", "฿", 2),
    ("TND", "د.ت", 3),
    ("TRY", "₺", 2),
    ("TWD", "NT$", 2),
    ("TZS", "TSh", 2),
    ("UAH", "₴", 2),
    ("UGX", "USh", 0),
    ("USD", "$", 2),
    ("UZS", "сўм", 2),
    ("VES", "Bs.S", 2),
    ("VND", "₫", 0),
    ("XAF", "FCFA", 0),
    ("XOF", "CFA", 0),
    ("ZAR", "R", 2),
    ("ZMW", "ZK", 2),
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("channels").delete().await?;
    db::table("currencies").delete().await?;

    for (id, currency) in (1..).zip(&params.allowed_currencies) {
        let (symbol, decimal) = CURRENCIES
            .iter()
            .find(|(code, ..)| code == currency)
            .map_or(("", 2), |&(_, symbol, decimal)| (symbol, decimal));

        db::table("currencies")
            .insert(values! {
                id: id,
                code: currency,
                name: trans(&format!("core.currencies.{currency}"), &params.default_locale),
                symbol: symbol,
                decimal: decimal,
            })
            .await?;
    }

    sync_sequences(&["currencies"]).await
}
