//! Port of `Webkul\Core\Concerns\CurrencyFormatter`, with the part of ICU's `NumberFormatter`
//! (`NumberFormatter::CURRENCY`) it relies on: the CLDR currency pattern, separators and currency
//! symbols of the locales Bagisto ships.

use crate::models::core::Currency;
use crate::support::translator;

/// `formatCurrency($price, $currency)`.
pub fn format_currency(price: f64, currency: &Currency) -> String {
    if currency
        .currency_position
        .as_deref()
        .is_some_and(|position| !position.is_empty())
    {
        return custom_currency_format(price, currency);
    }

    default_currency_format(price, currency)
}

/// `useDefaultCurrencyFormatter()`: the locale formatter, keeping its own symbol when the custom
/// symbol is the same one.
pub fn default_currency_format(price: f64, currency: &Currency) -> String {
    let formatter = NumberFormatter::currency(&translator::locale());

    match currency.symbol.as_deref().filter(|symbol| !symbol.is_empty()) {
        Some(symbol) if formatter.currency_symbol(&currency.code) != symbol => {
            formatter.format_with_symbol(price, symbol, 2)
        }
        _ => formatter.format_currency(price, &currency.code),
    }
}

/// `useCustomCurrencyFormatter()`: the locale's number with the currency's separators and decimals,
/// its symbol (else its code) placed by its position.
pub fn custom_currency_format(price: f64, currency: &Currency) -> String {
    let formatter = NumberFormatter::currency(&translator::locale());
    let decimals = usize::try_from(currency.decimal).unwrap_or(2);

    let formatted = formatter.format_with_symbol(price, "", decimals);
    let formatted = formatted.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}' || c == '\u{202f}');

    let group = (!currency.group_separator.is_empty()).then_some(currency.group_separator.as_str());
    let decimal =
        (currency.decimal > 0 && !currency.decimal_separator.is_empty()).then_some(currency.decimal_separator.as_str());

    let formatted: String = formatted
        .chars()
        .map(|c| {
            let c = c.to_string();
            match (group, decimal) {
                (Some(group), _) if c == formatter.data.group => group.to_owned(),
                (_, Some(decimal)) if c == formatter.data.decimal => decimal.to_owned(),
                _ => c,
            }
        })
        .collect();

    let symbol = currency
        .symbol
        .as_deref()
        .filter(|symbol| !symbol.is_empty())
        .unwrap_or(&currency.code);

    match currency.currency_position.as_deref() {
        Some("left_with_space") => format!("{symbol} {formatted}"),
        Some("right") => format!("{formatted}{symbol}"),
        Some("right_with_space") => format!("{formatted} {symbol}"),
        _ => format!("{symbol}{formatted}"),
    }
}

/// `currencySymbol($currency)`: the currency's custom symbol, else the locale's symbol for it.
pub fn currency_symbol(currency: &Currency) -> String {
    match currency.symbol.as_deref().filter(|symbol| !symbol.is_empty()) {
        Some(symbol) => symbol.to_owned(),
        None => locale_currency_symbol(&currency.code),
    }
}

/// `localeCurrencySymbol($code)`: the symbol the current locale uses for the currency code.
pub fn locale_currency_symbol(code: &str) -> String {
    NumberFormatter::currency(&translator::locale()).currency_symbol(code)
}

/// The CLDR data of one locale's currency format.
struct LocaleData {
    /// Whether the symbol goes before the number.
    prefix: bool,
    /// What separates the symbol from the number (`""` or a no-break space).
    spacing: &'static str,
    group: &'static str,
    decimal: &'static str,
    /// Indian grouping (`#,##,##0`) instead of groups of three.
    indian_grouping: bool,
}

const NBSP: &str = "\u{a0}";
const NNBSP: &str = "\u{202f}";

/// A `NumberFormatter($locale, NumberFormatter::CURRENCY)`.
pub struct NumberFormatter {
    locale: String,
    data: LocaleData,
}

impl NumberFormatter {
    pub fn currency(locale: &str) -> Self {
        let language = locale.split(['_', '-', '@']).next().unwrap_or("en");

        let data = match language {
            "de" | "es" | "it" | "ca" | "ro" => LocaleData::suffixed(".", ","),
            "fr" => LocaleData::suffixed(NNBSP, ","),
            "pl" | "ru" | "uk" => LocaleData::suffixed(NBSP, ","),
            "nl" | "pt" => LocaleData {
                prefix: true,
                spacing: NBSP,
                group: ".",
                decimal: ",",
                indian_grouping: false,
            },
            "tr" | "id" => LocaleData::prefixed(".", ","),
            "hi" | "bn" => LocaleData {
                indian_grouping: true,
                ..LocaleData::prefixed(",", ".")
            },
            "he" | "fa" | "ar" | "sw" => LocaleData {
                prefix: language != "he",
                spacing: NBSP,
                group: ",",
                decimal: ".",
                indian_grouping: false,
            },
            _ => LocaleData::prefixed(",", "."),
        };

        Self {
            locale: locale.to_owned(),
            data,
        }
    }

    /// `formatCurrency($price, $code)`: the price with the locale's symbol for the code, in the
    /// currency's own number of decimals.
    pub fn format_currency(&self, price: f64, code: &str) -> String {
        let symbol = self.currency_symbol(code);
        self.format_with_symbol(price, &symbol, fraction_digits(code))
    }

    /// `setSymbol(CURRENCY_SYMBOL, $symbol)` then `format($price)`.
    pub fn format_with_symbol(&self, price: f64, symbol: &str, decimals: usize) -> String {
        let number = self.format_number(price.abs(), decimals);
        let sign = if price < 0.0 && number.chars().any(|c| c.is_ascii_digit() && c != '0') {
            "-"
        } else {
            ""
        };

        if symbol.is_empty() {
            return format!("{sign}{number}");
        }

        // ICU's currency spacing: a symbol ending (or starting) in a letter is set apart from the digits...
        let spacing = if self.data.spacing.is_empty() && symbol.chars().all(char::is_alphabetic) {
            NBSP
        } else {
            self.data.spacing
        };

        if self.data.prefix {
            format!("{sign}{symbol}{spacing}{number}")
        } else {
            let spacing = if spacing.is_empty() { NBSP } else { spacing };
            format!("{sign}{number}{spacing}{symbol}")
        }
    }

    /// `getSymbol(CURRENCY_SYMBOL)` of a formatter for `locale@currency=code`.
    pub fn currency_symbol(&self, code: &str) -> String {
        let language = self.locale.split(['_', '-', '@']).next().unwrap_or("en");
        let region = self.locale.split(['_', '-']).nth(1).unwrap_or_default();

        let local = match (language, code) {
            ("pt", "BRL") if region == "BR" || region.is_empty() => Some("R$"),
            ("pt", "USD") => Some("US$"),
            ("hi" | "bn", "INR") => Some("₹"),
            ("ja", "JPY") => Some("￥"),
            ("ja", "CNY") => Some("元"),
            ("zh", "CNY") => Some("¥"),
            ("zh", "JPY") => Some("JP¥"),
            ("fr", "USD") => Some("$US"),
            ("es", "USD") => Some("US$"),
            ("ru", "RUB") => Some("₽"),
            ("uk", "UAH") => Some("₴"),
            ("pl", "PLN") => Some("zł"),
            ("tr", "TRY") => Some("₺"),
            _ => None,
        };

        if let Some(symbol) = local {
            return symbol.to_owned();
        }

        match code {
            "USD" => "$",
            "EUR" => "€",
            "GBP" => "£",
            "INR" => "₹",
            "JPY" => "¥",
            "CNY" => "CN¥",
            "CAD" => "CA$",
            "AUD" => "A$",
            "BRL" => "R$",
            "HKD" => "HK$",
            "ILS" => "₪",
            "KRW" => "₩",
            "MXN" => "MX$",
            "NZD" => "NZ$",
            "PHP" => "₱",
            "TWD" => "NT$",
            "VND" => "₫",
            "XAF" => "FCFA",
            "XCD" => "EC$",
            "XOF" => "F\u{202f}CFA",
            _ => code,
        }
        .to_owned()
    }

    fn format_number(&self, number: f64, decimals: usize) -> String {
        let formatted = crate::support::php::number_format(number, decimals, ".", "");
        let (integer, fraction) = formatted.split_once('.').unwrap_or((&formatted, ""));

        let grouped = if self.data.indian_grouping {
            group_indian(integer, self.data.group)
        } else {
            group_thousands(integer, self.data.group)
        };

        if fraction.is_empty() {
            grouped
        } else {
            format!("{grouped}{}{fraction}", self.data.decimal)
        }
    }
}

impl LocaleData {
    fn prefixed(group: &'static str, decimal: &'static str) -> Self {
        Self {
            prefix: true,
            spacing: "",
            group,
            decimal,
            indian_grouping: false,
        }
    }

    fn suffixed(group: &'static str, decimal: &'static str) -> Self {
        Self {
            prefix: false,
            spacing: NBSP,
            group,
            decimal,
            indian_grouping: false,
        }
    }
}

/// The number of decimals ISO 4217 gives the currency.
fn fraction_digits(code: &str) -> usize {
    match code {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI" | "VND"
        | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

fn group_thousands(integer: &str, separator: &str) -> String {
    let mut grouped = String::new();
    for (index, digit) in integer.chars().enumerate() {
        if index > 0 && (integer.len() - index).is_multiple_of(3) {
            grouped.push_str(separator);
        }
        grouped.push(digit);
    }
    grouped
}

fn group_indian(integer: &str, separator: &str) -> String {
    if integer.len() <= 3 {
        return integer.to_owned();
    }

    let (head, tail) = integer.split_at(integer.len() - 3);
    let mut grouped = String::new();
    for (index, digit) in head.chars().enumerate() {
        if index > 0 && (head.len() - index).is_multiple_of(2) {
            grouped.push_str(separator);
        }
        grouped.push(digit);
    }

    format!("{grouped}{separator}{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_currency_format() {
        let formatter = NumberFormatter::currency("en");

        assert_eq!(formatter.format_currency(1234.5, "EUR"), "€1,234.50");
        assert_eq!(formatter.format_currency(1234.5, "QBC"), "QBC\u{a0}1,234.50");
        assert_eq!(formatter.format_currency(-5.0, "USD"), "-$5.00");
        assert_eq!(formatter.format_with_symbol(1234.5, "", 2), "1,234.50");
    }

    #[test]
    fn indian_grouping() {
        assert_eq!(group_indian("1234567", ","), "12,34,567");
    }
}
