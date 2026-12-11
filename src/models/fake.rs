//! What Bagisto's factories take from PHP Faker and `core()` that Laravel for Rust's `Faker`
//! doesn't give directly.
//!
//! A factory definition can't await a query, so the `core()` values come from the loaded `core()`
//! snapshot (`support::core::load`), and before anything loaded it, from the channel the
//! installer seeds.

use std::time::{SystemTime, UNIX_EPOCH};

use laravel::model::Faker;

use crate::support::core::{self, config};
use crate::support::translator;

/// The channel the installer seeds (`Core\ChannelTableSeeder`).
const INSTALLED_CHANNEL_ID: u32 = 1;
const INSTALLED_CHANNEL_THEME: &str = "default";

/// PHP Faker's `currencyCode` values.
const CURRENCY_CODES: &[&str] = &[
    "AED", "AFN", "ALL", "AMD", "ANG", "AOA", "ARS", "AUD", "AWG", "AZN", "BAM", "BBD", "BDT", "BGN", "BHD", "BIF",
    "BMD", "BND", "BOB", "BRL", "BSD", "BTN", "BWP", "BYN", "BZD", "CAD", "CDF", "CHF", "CLP", "CNY", "COP", "CRC",
    "CUC", "CUP", "CVE", "CZK", "DJF", "DKK", "DOP", "DZD", "EGP", "ERN", "ETB", "EUR", "FJD", "FKP", "GBP", "GEL",
    "GHS", "GIP", "GMD", "GNF", "GTQ", "GYD", "HKD", "HNL", "HRK", "HTG", "HUF", "IDR", "ILS", "INR", "IQD", "IRR",
    "ISK", "JMD", "JOD", "JPY", "KES", "KGS", "KHR", "KMF", "KPW", "KRW", "KWD", "KYD", "KZT", "LAK", "LBP", "LKR",
    "LRD", "LSL", "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT", "MOP", "MRU", "MUR", "MVR", "MWK", "MXN", "MYR",
    "MZN", "NAD", "NGN", "NIO", "NOK", "NPR", "NZD", "OMR", "PAB", "PEN", "PGK", "PHP", "PKR", "PLN", "PYG", "QAR",
    "RON", "RSD", "RUB", "RWF", "SAR", "SBD", "SCR", "SDG", "SEK", "SGD", "SHP", "SLL", "SOS", "SRD", "STN", "SVC",
    "SYP", "SZL", "THB", "TJS", "TMT", "TND", "TOP", "TRY", "TTD", "TWD", "TZS", "UAH", "UGX", "USD", "UYU", "UZS",
    "VES", "VND", "VUV", "WST", "XAF", "XCD", "XOF", "XPF", "YER", "ZAR", "ZMW",
];

/// PHP Faker's `languageCode` values.
const LANGUAGE_CODES: &[&str] = &[
    "aa", "ab", "ae", "af", "ak", "am", "an", "ar", "as", "av", "ay", "az", "ba", "be", "bg", "bh", "bi", "bm", "bn",
    "bo", "br", "bs", "ca", "ce", "ch", "co", "cr", "cs", "cu", "cv", "cy", "da", "de", "dv", "dz", "ee", "el", "en",
    "eo", "es", "et", "eu", "fa", "ff", "fi", "fj", "fo", "fr", "fy", "ga", "gd", "gl", "gn", "gu", "gv", "ha", "he",
    "hi", "ho", "hr", "ht", "hu", "hy", "hz", "ia", "id", "ie", "ig", "ii", "ik", "io", "is", "it", "iu", "ja", "jv",
    "ka", "kg", "ki", "kj", "kk", "kl", "km", "kn", "ko", "kr", "ks", "ku", "kv", "kw", "ky", "la", "lb", "lg", "li",
    "ln", "lo", "lt", "lu", "lv", "mg", "mh", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "na", "nb", "nd", "ne",
    "ng", "nl", "nn", "no", "nr", "nv", "ny", "oc", "oj", "om", "or", "os", "pa", "pi", "pl", "ps", "pt", "qu", "rm",
    "rn", "ro", "ru", "rw", "sa", "sc", "sd", "se", "sg", "si", "sk", "sl", "sm", "sn", "so", "sq", "sr", "ss", "st",
    "su", "sv", "sw", "ta", "te", "tg", "th", "ti", "tk", "tl", "tn", "to", "tr", "ts", "tt", "tw", "ty", "ug", "uk",
    "ur", "uz", "ve", "vi", "vo", "wa", "wo", "xh", "yi", "yo", "za", "zh", "zu",
];

/// `preg_replace('/[^a-zA-Z ]/', '', $this->faker->name())`.
pub(crate) fn letters_name(fake: &mut Faker) -> String {
    fake.name()
        .chars()
        .filter(|c| c.is_ascii_alphabetic() || *c == ' ')
        .collect()
}

/// `$this->faker->lexify($pattern)`: each `?` becomes a random lowercase letter.
pub(crate) fn lexify(fake: &mut Faker, pattern: &str) -> String {
    pattern
        .chars()
        .map(|c| match c {
            '?' => char::from(b'a' + fake.number(0..26_u8)),
            c => c,
        })
        .collect()
}

/// `$this->faker->paragraph()`, whose sentences PHP Faker joins with spaces.
pub(crate) fn paragraph(fake: &mut Faker) -> String {
    fake.paragraph().replace('\n', " ")
}

/// `substr($this->faker->paragraph, 0, 50)`.
pub(crate) fn short_paragraph(fake: &mut Faker) -> String {
    paragraph(fake).chars().take(50).collect()
}

/// `$this->faker->title()`: a person's title, such as `Dr.`.
pub(crate) fn person_title(fake: &mut Faker) -> String {
    (*fake.pick(&["Mr.", "Mrs.", "Ms.", "Miss", "Dr.", "Prof."])).to_owned()
}

/// `uniqid()`: the current time in microseconds, as 13 hex digits.
pub(crate) fn uniqid() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{:08x}{:05x}", now.as_secs(), now.subsec_micros())
}

/// A `currencyCode` that no currency has yet.
pub(crate) fn unused_currency_code(fake: &mut Faker) -> String {
    let taken = match core::try_current() {
        Some(core) => core
            .all_currencies()
            .iter()
            .map(|currency| currency.code.clone())
            .collect(),
        None => vec![config::app_currency()],
    };
    unused(fake, CURRENCY_CODES, &taken)
}

/// A `languageCode` that no locale has yet.
pub(crate) fn unused_language_code(fake: &mut Faker) -> String {
    let taken = match core::try_current() {
        Some(core) => core.all_locales().iter().map(|locale| locale.code.clone()).collect(),
        None => vec![translator::locale()],
    };
    unused(fake, LANGUAGE_CODES, &taken)
}

/// A code of `codes` that is neither `taken` nor given before in this application.
fn unused(fake: &mut Faker, codes: &[&str], taken: &[String]) -> String {
    let count = u32::try_from(codes.len()).expect("a short list of codes");
    loop {
        let code = codes[fake.unique().number(0..count) as usize];
        if !taken.iter().any(|taken| taken == code) {
            return code.to_owned();
        }
    }
}

/// `core()->getCurrentChannel()->id`.
pub(crate) fn current_channel_id() -> u32 {
    core::try_current()
        .and_then(|core| core.current_channel().map(|channel| channel.id))
        .unwrap_or(INSTALLED_CHANNEL_ID)
}

/// `core()->getDefaultChannel()`'s id and theme.
pub(crate) fn default_channel() -> (u32, Option<String>) {
    core::try_current()
        .and_then(|core| {
            core.default_channel()
                .map(|channel| (channel.id, channel.theme.clone()))
        })
        .unwrap_or_else(|| (INSTALLED_CHANNEL_ID, Some(INSTALLED_CHANNEL_THEME.to_owned())))
}

/// `core()->getCurrentLocale()->code`.
pub(crate) fn current_locale_code() -> String {
    core::try_current()
        .and_then(|core| core.current_locale().map(|locale| locale.code.clone()))
        .unwrap_or_else(translator::locale)
}
