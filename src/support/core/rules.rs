//! Ports of the validation rules of `Webkul\Core\Rules`.

use std::sync::LazyLock;

use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};
use serde_json::Value;

use crate::http::input::Submitted;
use crate::models::core::CountryState;
use crate::support::translator::trans;

/// `Webkul\Core\Rules\Code`: a letter followed by letters, digits and underscores.
pub struct Code;

impl ValidationRule for Code {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        static PATTERN: LazyLock<regex::Regex> = LazyLock::new(|| pattern(r"^[a-zA-Z]+[a-zA-Z0-9_]+$"));

        check(field, &PATTERN, "core::validation.code")
    }
}

/// `Webkul\Core\Rules\Decimal`: an unsigned decimal with up to four decimal places.
pub struct Decimal;

static DECIMAL: LazyLock<regex::Regex> = LazyLock::new(|| pattern(r"^\d*(\.\d{1,4})?$"));

impl Decimal {
    pub fn matches(value: &str) -> bool {
        DECIMAL.is_match(value)
    }
}

impl ValidationRule for Decimal {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        check(field, &DECIMAL, "core::validation.decimal")
    }
}

/// `Webkul\Core\Rules\PhoneNumber`: digits with an optional leading plus, and the separators
/// people write numbers with.
pub struct PhoneNumber;

impl ValidationRule for PhoneNumber {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        static PATTERN: LazyLock<regex::Regex> = LazyLock::new(|| pattern(r"^\+?[\s(]*\d[\d\s.\-()]*$"));

        check(field, &PATTERN, "core::validation.phone-number")
    }
}

/// `Webkul\Core\Rules\PostCode`: letters and digits, with spaces or hyphens inside.
pub struct PostCode;

impl ValidationRule for PostCode {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        static PATTERN: LazyLock<regex::Regex> = LazyLock::new(|| pattern(r"^[a-zA-Z0-9][a-zA-Z0-9\s-]*[a-zA-Z0-9]$"));

        check(field, &PATTERN, "core::validation.postcode")
    }
}

/// `Webkul\Core\Rules\Slug`: unicode letters and digits joined by single hyphens.
pub struct Slug;

static SLUG: LazyLock<regex::Regex> = LazyLock::new(|| pattern(r"^[\p{L}\p{M}\p{N}]+(?:-[\p{L}\p{M}\p{N}]+)*$"));

impl Slug {
    pub fn matches(value: &str) -> bool {
        SLUG.is_match(value)
    }
}

impl ValidationRule for Slug {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        check(field, &SLUG, "core::validation.slug")
    }
}

/// `Webkul\Core\Rules\Address`: a street address of at most 60 characters in any supported script.
pub struct Address;

impl ValidationRule for Address {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        static PATTERN: LazyLock<regex::Regex> = LazyLock::new(|| {
            pattern(
                r"(?i)^[a-zA-Z0-9\s'\p{Arabic}\p{Bengali}\p{Hebrew}\p{Latin}\p{Sinhala}\p{Cyrillic}\p{Devanagari}\p{Hiragana}\p{Katakana}\p{Han}\-,\(\)]{1,60}$",
            )
        });

        check(field, &PATTERN, "core::validation.address")
    }
}

/// `Webkul\Core\Rules\AddressLines`: street lines that fit the address column once joined.
pub struct AddressLines;

impl AddressLines {
    pub const MAX_LENGTH: usize = 255;
}

impl ValidationRule for AddressLines {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(lines) = field.value.and_then(InputValue::as_array) else {
            return Ok(());
        };

        let joined = lines
            .iter()
            .map(|line| scalar_text(line).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");

        if joined.chars().count() > Self::MAX_LENGTH {
            let max = Self::MAX_LENGTH.to_string();
            return Err(field.reject(Message::new(trans("validation.max.string", &[("max", &max)]))));
        }

        Ok(())
    }
}

/// `Webkul\Core\Rules\CommaSeparatedInteger`: a comma separated list of unsigned integers.
pub struct CommaSeparatedInteger;

impl CommaSeparatedInteger {
    /// `isCommaSeparatedInteger($attribute, $value)`.
    pub fn is_comma_separated_integer(&self, _attribute: &str, value: &str) -> bool {
        value.split(',').all(|integer| {
            let integer = integer.trim();
            !integer.is_empty() && integer.bytes().all(|byte| byte.is_ascii_digit())
        })
    }
}

impl ValidationRule for CommaSeparatedInteger {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let value = field.value.and_then(scalar_text).unwrap_or_default();

        if !self.is_comma_separated_integer(field.name, &value) {
            return Err(reject(field, "core::validation.comma-separated-integer"));
        }

        Ok(())
    }
}

/// `Webkul\Core\Rules\Regex`: a regular expression both the server and the browser can compile.
pub struct Regex;

impl Regex {
    /// The modifiers PCRE and JavaScript share.
    pub const SHARED_MODIFIERS: &str = "imsu";

    /// `Regex::isUsable($pattern)`: a `/pattern/modifiers` string with only the shared modifiers,
    /// whose pattern compiles.
    pub fn is_usable(pattern: &Value) -> bool {
        let Some(pattern) = pattern.as_str() else {
            return false;
        };

        compile_delimited(pattern).is_some()
    }
}

impl ValidationRule for Regex {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let value = match field.value.map(Submitted::of) {
            Some(Submitted::String(text)) => Value::String(text.to_owned()),
            _ => Value::Null,
        };

        if !Self::is_usable(&value) {
            return Err(reject(field, "core::validation.regex"));
        }

        Ok(())
    }
}

/// Compile a `/pattern/modifiers` regular expression the way `preg_match` would, when it only
/// uses the modifiers PCRE and JavaScript share.
pub fn compile_delimited(pattern: &str) -> Option<regex::Regex> {
    let body = pattern.trim().strip_prefix('/')?;
    let end = body.rfind('/')?;
    let (expression, modifiers) = (&body[..end], &body[end + 1..]);

    if expression.is_empty() || !modifiers.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return None;
    }

    if modifiers
        .chars()
        .any(|modifier| !Regex::SHARED_MODIFIERS.contains(modifier))
    {
        return None;
    }

    regex::RegexBuilder::new(expression)
        .case_insensitive(modifiers.contains('i'))
        .multi_line(modifiers.contains('m'))
        .dot_matches_new_line(modifiers.contains('s'))
        .build()
        .ok()
}

/// `Webkul\Core\Rules\StateBelongsToCountry`: a state code the country has, for a country with a
/// state list.
pub struct StateBelongsToCountry {
    pub country_code: Value,
}

impl StateBelongsToCountry {
    pub fn new(country_code: Value) -> Self {
        Self { country_code }
    }

    fn normalize(code: &str) -> String {
        code.trim().to_lowercase()
    }
}

impl ValidationRule for StateBelongsToCountry {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(country_code) = self.country_code.as_str().filter(|code| !code.trim().is_empty()) else {
            return Ok(());
        };

        if field.value.is_none_or(is_blank) {
            return Ok(());
        }

        let codes: Vec<String> = CountryState::query()
            .filter(CountryState::country_code.eq(country_code.trim().to_uppercase()))
            .get()
            .await?
            .into_iter()
            .filter_map(|state| state.code)
            .collect();

        if codes.is_empty() {
            return Ok(());
        }

        let belongs = field
            .value
            .and_then(InputValue::as_str)
            .is_some_and(|value| codes.iter().any(|code| Self::normalize(code) == Self::normalize(value)));

        if !belongs {
            return Err(reject(field, "validation.in"));
        }

        Ok(())
    }
}

fn pattern(expression: &str) -> regex::Regex {
    regex::Regex::new(expression).expect("the rule's pattern compiles")
}

/// `preg_match($pattern, $value)`, failing the field with the translated message.
fn check(field: &Field<'_>, pattern: &regex::Regex, message: &str) -> Result<(), RuleError> {
    let value = field.value.and_then(scalar_text).unwrap_or_default();

    if !pattern.is_match(&value) {
        return Err(reject(field, message));
    }

    Ok(())
}

fn reject(field: &Field<'_>, message: &str) -> RuleError {
    field.reject(Message::new(trans(message, &[])))
}

/// A scalar input as PHP casts it to a string; `None` for arrays, objects and files.
fn scalar_text(value: &InputValue) -> Option<String> {
    match Submitted::of(value) {
        Submitted::Null => Some(String::new()),
        Submitted::Bool(flag) => Some(if flag { "1".to_owned() } else { String::new() }),
        Submitted::Number(number) => Some(number.to_string()),
        Submitted::String(text) => Some(text.to_owned()),
        _ => None,
    }
}

/// Laravel's `blank()`.
fn is_blank(value: &InputValue) -> bool {
    match Submitted::of(value) {
        Submitted::Null => true,
        Submitted::String(text) => text.trim().is_empty(),
        Submitted::Array(items) => items.is_empty(),
        _ => false,
    }
}

/// `Webkul\Customer\Rules\VatIdRule`: a VAT id in the format of the country its first two letters
/// name, else of the form's country, as `VatValidator` checks it.
pub struct VatIdRule {
    pub country: Value,
}

impl VatIdRule {
    pub fn new(country: Value) -> Self {
        Self { country }
    }

    /// `VatValidator::$pattern_expression`.
    fn pattern_of(country: &str) -> Option<&'static str> {
        Some(match country {
            "AE" => r"\d{15}",
            "AL" => r"[A-Z]\d{8}[A-Z]",
            "AR" => r"\d{11}",
            "AT" => r"U[A-Z\d]{8}",
            "AU" => r"\d{11}",
            "BE" => r"(0\d{9}|\d{10})",
            "BG" => r"\d{9,10}",
            "BR" => r"\d{14}",
            "CH" => r"E\d{9}",
            "CL" => r"\d{7,8}[\dK]",
            "CN" => r"\d{15}|\d{18}|\d{20}",
            "CO" => r"\d{9,10}",
            "CY" => r"\d{8}[A-Z]",
            "CZ" => r"\d{8,10}",
            "DE" => r"\d{9}",
            "DK" => r"(\d{2} ?){3}\d{2}",
            "EE" => r"\d{9}",
            "EL" => r"\d{9}",
            "ES" => r"[A-Z]\d{7}[A-Z]|\d{8}[A-Z]|[A-Z]\d{8}",
            "FI" => r"\d{8}",
            "FR" => r"([A-Z]{2}|\d{2})\d{9}",
            "GB" => r"\d{9}|\d{12}|(GD|HA)\d{3}",
            "HR" => r"\d{11}",
            "HU" => r"\d{8}",
            "ID" => r"\d{15}|\d{16}",
            "IE" => r"[A-Z\d]{8}|[A-Z\d]{9}",
            "IL" => r"\d{9}",
            "IN" => r"\d{2}[A-Z]{5}\d{4}[A-Z]\d[A-Z\d][A-Z]",
            "IS" => r"\d{5,6}",
            "IT" => r"\d{11}",
            "JP" => r"\d{12}|\d{13}",
            "KR" => r"\d{10}",
            "LT" => r"(\d{9}|\d{12})",
            "LU" => r"\d{8}",
            "LV" => r"\d{11}",
            "ME" => r"\d{13}",
            "MT" => r"\d{8}",
            "MX" => r"[A-Z&Ñ]{3,4}\d{6}[A-Z\d]{3}",
            "MY" => r"\d{12}",
            "NL" => r"\d{9}B\d{2}",
            "NO" => r"\d{9}",
            "NZ" => r"\d{8,9}",
            "PH" => r"\d{12}",
            "PL" => r"\d{10}",
            "PT" => r"\d{9}",
            "RO" => r"\d{2,10}",
            "RS" => r"\d{9}",
            "RU" => r"\d{10}|\d{12}",
            "SA" => r"\d{15}",
            "SE" => r"\d{12}",
            "SI" => r"\d{8}",
            "SK" => r"\d{10}",
            "TH" => r"\d{13}",
            "TR" => r"\d{10}",
            "TW" => r"\d{8}",
            "UA" => r"\d{8}|\d{10}|\d{12}",
            "VN" => r"\d{10}|\d{13}",
            "XI" => r"\d{9}|\d{12}|(GD|HA)\d{3}",
            "ZA" => r"\d{10}",
            _ => return None,
        })
    }

    /// `VatValidator::validate($vatNumber, $formCountry)`: PHP's `preg_match('/^a|b$/')` anchors
    /// only the outer alternatives, as here.
    fn is_valid(vat_number: &str, form_country: Option<&str>) -> bool {
        let clean = vat_number
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_uppercase();

        let mut country = clean.get(..2).unwrap_or(&clean);
        let mut number = clean.get(2..).unwrap_or("");

        if Self::pattern_of(country).is_none() {
            let Some(form_country) = form_country.filter(|code| !code.is_empty()) else {
                return true;
            };

            if Self::pattern_of(form_country).is_none() {
                return true;
            }

            country = form_country;
            number = &clean;
        }

        Self::pattern_of(country)
            .and_then(|expression| regex::Regex::new(&format!("^{expression}$")).ok())
            .is_some_and(|pattern| pattern.is_match(number))
    }
}

impl ValidationRule for VatIdRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field
            .value
            .and_then(scalar_text)
            .filter(|value| !value.is_empty() && value != "0")
        else {
            return Ok(());
        };

        if !Self::is_valid(&value, self.country.as_str()) {
            return Err(reject(field, "customer::app.validations.vat-id.invalid-format"));
        }

        Ok(())
    }
}
