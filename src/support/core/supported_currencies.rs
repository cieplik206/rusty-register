//! Port of `Webkul\Core\Helpers\SupportedCurrencies`: every currency Bagisto ships.

use crate::support::translator;

/// A shipped currency: the suffix of the translation key its label is read from, and the symbol
/// and minor units it is seeded with.
#[derive(Debug, Clone, Copy)]
pub struct SupportedCurrency {
    pub code: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    pub decimal: u8,
}

const fn currency(code: &'static str, name: &'static str, symbol: &'static str, decimal: u8) -> SupportedCurrency {
    SupportedCurrency {
        code,
        name,
        symbol,
        decimal,
    }
}

/// `SupportedCurrencies::ALL`, the single place a currency is added, in Bagisto's order.
pub const ALL: [SupportedCurrency; 73] = [
    currency("AED", "united-arab-emirates-dirham", "د.إ", 2),
    currency("ARS", "argentine-peso", "$", 2),
    currency("AUD", "australian-dollar", "A$", 2),
    currency("BDT", "bangladeshi-taka", "৳", 2),
    currency("BHD", "bahraini-dinar", ".د.ب", 3),
    currency("BIF", "burundian-franc", "FBu", 0),
    currency("BRL", "brazilian-real", "R$", 2),
    currency("CAD", "canadian-dollar", "C$", 2),
    currency("CDF", "congolese-franc", "FC", 2),
    currency("CHF", "swiss-franc", "CHF", 2),
    currency("CLP", "chilean-peso", "$", 0),
    currency("CNY", "chinese-yuan", "¥", 2),
    currency("COP", "colombian-peso", "$", 2),
    currency("CZK", "czech-koruna", "Kč", 2),
    currency("DKK", "danish-krone", "kr", 2),
    currency("DZD", "algerian-dinar", "د.ج", 2),
    currency("EGP", "egyptian-pound", "E£", 2),
    currency("EUR", "euro", "€", 2),
    currency("FJD", "fijian-dollar", "FJ$", 2),
    currency("GBP", "british-pound-sterling", "£", 2),
    currency("HKD", "hong-kong-dollar", "HK$", 2),
    currency("HUF", "hungarian-forint", "Ft", 2),
    currency("IDR", "indonesian-rupiah", "Rp", 2),
    currency("ILS", "israeli-new-shekel", "₪", 2),
    currency("INR", "indian-rupee", "₹", 2),
    currency("JOD", "jordanian-dinar", "د.ا", 3),
    currency("JPY", "japanese-yen", "¥", 0),
    currency("KES", "kenyan-shilling", "Ksh", 2),
    currency("KRW", "south-korean-won", "₩", 0),
    currency("KWD", "kuwaiti-dinar", "د.ك", 3),
    currency("KZT", "kazakhstani-tenge", "₸", 2),
    currency("LBP", "lebanese-pound", "ل.ل", 2),
    currency("LKR", "sri-lankan-rupee", "₨", 2),
    currency("LYD", "libyan-dinar", "ل.د", 3),
    currency("MAD", "moroccan-dirham", "د.م.", 2),
    currency("MUR", "mauritian-rupee", "₨", 2),
    currency("MXN", "mexican-peso", "$", 2),
    currency("MYR", "malaysian-ringgit", "RM", 2),
    currency("NGN", "nigerian-naira", "₦", 2),
    currency("NOK", "norwegian-krone", "kr", 2),
    currency("NPR", "nepalese-rupee", "₨", 2),
    currency("NZD", "new-zealand-dollar", "NZ$", 2),
    currency("OMR", "omani-rial", "﷼", 3),
    currency("PAB", "panamanian-balboa", "B/.", 2),
    currency("PEN", "peruvian-nuevo-sol", "S/", 2),
    currency("PHP", "philippine-peso", "₱", 2),
    currency("PKR", "pakistani-rupee", "₨", 2),
    currency("PLN", "polish-zloty", "zł", 2),
    currency("PYG", "paraguayan-guarani", "₲", 0),
    currency("QAR", "qatari-rial", "﷼", 2),
    currency("RON", "romanian-leu", "lei", 2),
    currency("RUB", "russian-ruble", "₽", 2),
    currency("RWF", "rwandan-franc", "RF", 0),
    currency("SAR", "saudi-riyal", "﷼", 2),
    currency("SEK", "swedish-krona", "kr", 2),
    currency("SGD", "singapore-dollar", "S$", 2),
    currency("SOS", "somali-shilling", "S", 2),
    currency("SSP", "south-sudanese-pound", "£", 2),
    currency("THB", "thai-baht", "฿", 2),
    currency("TND", "tunisian-dinar", "د.ت", 3),
    currency("TRY", "turkish-lira", "₺", 2),
    currency("TWD", "new-taiwan-dollar", "NT$", 2),
    currency("TZS", "tanzanian-shilling", "TSh", 2),
    currency("UAH", "ukrainian-hryvnia", "₴", 2),
    currency("UGX", "ugandan-shilling", "USh", 0),
    currency("USD", "united-states-dollar", "$", 2),
    currency("UZS", "uzbekistani-som", "сўм", 2),
    currency("VES", "venezuelan-bolívar", "Bs.S", 2),
    currency("VND", "vietnamese-dong", "₫", 0),
    currency("XAF", "cfa-franc-beac", "FCFA", 0),
    currency("XOF", "cfa-franc-bceao", "CFA", 0),
    currency("ZAR", "south-african-rand", "R", 2),
    currency("ZMW", "zambian-kwacha", "ZK", 2),
];

/// `SupportedCurrencies::codes()`.
pub fn codes() -> Vec<&'static str> {
    ALL.iter().map(|currency| currency.code).collect()
}

/// `SupportedCurrencies::options()`: the code and label of every currency, in the current locale.
pub fn options() -> Vec<(&'static str, String)> {
    ALL.iter()
        .map(|currency| {
            let key = format!(
                "installer::app.installer.index.environment-configuration.{}",
                currency.name
            );

            (currency.code, translator::trans(&key, &[]))
        })
        .collect()
}

/// `SupportedCurrencies::symbol($code)`.
pub fn symbol(code: &str) -> &'static str {
    ALL.iter()
        .find(|currency| currency.code == code)
        .map_or("", |currency| currency.symbol)
}

/// `SupportedCurrencies::decimal($code)`.
pub fn decimal(code: &str) -> u8 {
    ALL.iter()
        .find(|currency| currency.code == code)
        .map_or(2, |currency| currency.decimal)
}
