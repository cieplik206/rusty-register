//! Port of `Webkul\Core\Helpers\SupportedLocales`: every locale Bagisto ships.

/// A shipped locale: the suffix of the translation key its label is read from, and the writing
/// direction it is seeded with.
#[derive(Debug, Clone, Copy)]
pub struct SupportedLocale {
    pub code: &'static str,
    pub name: &'static str,
    pub direction: &'static str,
}

const fn locale(code: &'static str, name: &'static str, direction: &'static str) -> SupportedLocale {
    SupportedLocale { code, name, direction }
}

/// `SupportedLocales::ALL`, the single place a locale is added.
pub const ALL: [SupportedLocale; 23] = [
    locale("ar", "arabic", "rtl"),
    locale("bn", "bengali", "ltr"),
    locale("ca", "catalan", "ltr"),
    locale("de", "german", "ltr"),
    locale("en", "english", "ltr"),
    locale("es", "spanish", "ltr"),
    locale("fa", "persian", "rtl"),
    locale("fr", "french", "ltr"),
    locale("he", "hebrew", "rtl"),
    locale("hi_IN", "hindi", "ltr"),
    locale("id", "indonesian", "ltr"),
    locale("it", "italian", "ltr"),
    locale("ja", "japanese", "ltr"),
    locale("nl", "dutch", "ltr"),
    locale("pl", "polish", "ltr"),
    locale("pt_BR", "portuguese", "ltr"),
    locale("ro", "romanian", "ltr"),
    locale("ru", "russian", "ltr"),
    locale("sin", "sinhala", "ltr"),
    locale("sw", "swahili", "ltr"),
    locale("tr", "turkish", "ltr"),
    locale("uk", "ukrainian", "ltr"),
    locale("zh_CN", "chinese", "ltr"),
];

/// `SupportedLocales::codes()`.
pub fn codes() -> Vec<&'static str> {
    ALL.iter().map(|locale| locale.code).collect()
}

/// `SupportedLocales::options()`: the code and label of every locale, in the current locale.
pub fn options() -> Vec<(&'static str, String)> {
    ALL.iter()
        .map(|locale| {
            let key = format!("installer::app.installer.index.{}", locale.name);

            (locale.code, crate::support::translator::trans(&key, &[]))
        })
        .collect()
}

/// `SupportedLocales::direction($code)`.
pub fn direction(code: &str) -> &'static str {
    ALL.iter()
        .find(|locale| locale.code == code)
        .map_or("ltr", |locale| locale.direction)
}
