//! `Validator::make($rowData, $rules)` for the rules the importers check a row with: which rule
//! failed first on each column (`$validator->failed()`), and its message.

use std::sync::LazyLock;

use laravel::time::civil::Date;
use serde_json::{Map, Value};

use super::source::php_string;
use crate::support::php;
use crate::support::translator::trans;

/// A rule of a column, as a string rule or rule object names it.
#[derive(Clone)]
pub enum Rule {
    Required,
    Nullable,
    Sometimes,
    String,
    Numeric,
    Boolean,
    Email,
    Max(f64),
    Min(f64),
    In(Vec<String>),
    DateFormat(&'static str),
    /// `before:$date`, of a date `strtotime` reads (`today`).
    Before(&'static str),
    Regex(&'static LazyLock<regex::Regex>),
    /// `required_if:$other,$values`.
    RequiredIf(&'static str, Vec<String>),
    Integer,
    Url,
    Date,
    /// `after_or_equal:$other`, of another column's date.
    AfterOrEqual(String),
    /// `lt:$other`, below another column's value.
    Lt(String),
    /// `regex:$pattern` of a pattern only known at run time; `None` when it does not compile.
    Pattern(Option<regex::Regex>),
    /// A closure rule whose outcome is already known, with the message it fails with (its
    /// `:attribute` replaced when it fails).
    Closure {
        passes: bool,
        message: String,
    },
    /// A rule object: its class, and the message key it fails with.
    Object {
        class: &'static str,
        passes: fn(&str) -> bool,
        message: &'static str,
    },
}

impl Rule {
    /// The rule's name in `failed()`.
    fn code(&self) -> String {
        match self {
            Self::Required => "Required".to_owned(),
            Self::Nullable => "Nullable".to_owned(),
            Self::Sometimes => "Sometimes".to_owned(),
            Self::String => "String".to_owned(),
            Self::Numeric => "Numeric".to_owned(),
            Self::Boolean => "Boolean".to_owned(),
            Self::Email => "Email".to_owned(),
            Self::Max(_) => "Max".to_owned(),
            Self::Min(_) => "Min".to_owned(),
            Self::In(_) => "In".to_owned(),
            Self::DateFormat(_) => "DateFormat".to_owned(),
            Self::Before(_) => "Before".to_owned(),
            Self::Regex(_) => "Regex".to_owned(),
            Self::RequiredIf(..) => "RequiredIf".to_owned(),
            Self::Integer => "Integer".to_owned(),
            Self::Url => "Url".to_owned(),
            Self::Date => "Date".to_owned(),
            Self::AfterOrEqual(_) => "AfterOrEqual".to_owned(),
            Self::Lt(_) => "Lt".to_owned(),
            Self::Pattern(_) => "Regex".to_owned(),
            Self::Closure { .. } => "Illuminate\\Validation\\ClosureValidationRule".to_owned(),
            Self::Object { class, .. } => (*class).to_owned(),
        }
    }

    /// Whether the rule runs on a missing or blank value (`$implicitRules`).
    fn is_implicit(&self) -> bool {
        matches!(self, Self::Required | Self::RequiredIf(..))
    }
}

/// A column that failed: the first rule it failed, and that rule's message.
pub struct Failure {
    pub attribute: String,
    pub code: String,
    pub message: String,
}

/// The columns of `data` that fail their rules, in the order the rules list them.
pub fn validate<A: AsRef<str>>(data: &Map<String, Value>, rules: &[(A, Vec<Rule>)]) -> Vec<Failure> {
    let mut failures = Vec::new();

    for (attribute, attribute_rules) in rules {
        let attribute = attribute.as_ref();
        let present = data.contains_key(attribute);
        let value = data.get(attribute).unwrap_or(&Value::Null);
        let nullable = attribute_rules.iter().any(|rule| matches!(rule, Rule::Nullable));
        // `$numericRules`, which `lt` joins when the value is numeric (`shouldBeNumeric()`).
        let numeric = attribute_rules
            .iter()
            .any(|rule| matches!(rule, Rule::Numeric | Rule::Integer))
            || (is_numeric(value) && attribute_rules.iter().any(|rule| matches!(rule, Rule::Lt(_))));

        if attribute_rules.iter().any(|rule| matches!(rule, Rule::Sometimes)) && !present {
            continue;
        }

        for rule in attribute_rules {
            if !is_validatable(rule, present, value, nullable) {
                continue;
            }

            if let Some(message) = check(rule, attribute, value, data, numeric) {
                failures.push(Failure {
                    attribute: attribute.to_owned(),
                    code: rule.code(),
                    message,
                });

                break;
            }
        }
    }

    failures
}

/// `isValidatable()`: a blank or missing value is checked by the implicit rules only, and a null
/// one of a `nullable` column by none but those.
fn is_validatable(rule: &Rule, present: bool, value: &Value, nullable: bool) -> bool {
    if let Value::String(text) = value
        && text.trim().is_empty()
    {
        return rule.is_implicit();
    }

    if !present && !rule.is_implicit() {
        return false;
    }

    rule.is_implicit() || !nullable || !value.is_null()
}

/// The rule's message when `value` fails it.
fn check(rule: &Rule, attribute: &str, value: &Value, data: &Map<String, Value>, numeric: bool) -> Option<String> {
    let name = displayable_attribute(attribute);
    let message = |key: &str, replace: &[(&str, &str)]| {
        let mut replacements = vec![("attribute", name.as_str())];
        replacements.extend_from_slice(replace);
        trans(&format!("validation.{key}"), &replacements)
    };

    match rule {
        Rule::Nullable | Rule::Sometimes => None,
        Rule::Required => (!is_filled(value)).then(|| message("required", &[])),
        Rule::String => (!value.is_string()).then(|| message("string", &[])),
        Rule::Numeric => (!is_numeric(value)).then(|| message("numeric", &[])),
        Rule::Boolean => {
            let accepted = match value {
                Value::Bool(_) => true,
                Value::Number(number) => number.as_i64().is_some_and(|number| number == 0 || number == 1),
                Value::String(text) => text == "0" || text == "1",
                _ => false,
            };

            (!accepted).then(|| message("boolean", &[]))
        }
        Rule::Email => (!value.as_str().is_some_and(is_email)).then(|| message("email", &[])),
        Rule::Max(max) => {
            let (size, kind) = size(value, numeric);
            let limit = php_string(&serde_json::json!(max));

            (size > *max).then(|| message(&format!("max.{kind}"), &[("max", &limit)]))
        }
        Rule::Min(min) => {
            let (size, kind) = size(value, numeric);
            let limit = php_string(&serde_json::json!(min));

            (size < *min).then(|| message(&format!("min.{kind}"), &[("min", &limit)]))
        }
        Rule::In(values) => {
            let text = php_string(value);
            let found = !value.is_array() && values.iter().any(|allowed| loosely_equal_strings(&text, allowed));

            (!found).then(|| message("in", &[]))
        }
        Rule::DateFormat(format) => {
            let passes = scalar_text(value).is_some_and(|text| parse_exact_date(format, &text).is_some());

            (!passes).then(|| message("date_format", &[("format", format)]))
        }
        Rule::Before(date) => {
            let format = Some("Y-m-d");
            let passes = scalar_text(value)
                .and_then(|text| parse_date(format, &text))
                .zip(parse_date(None, date))
                .is_some_and(|(first, second)| first < second);

            (!passes).then(|| message("before", &[("date", date)]))
        }
        Rule::Regex(pattern) => {
            let passes = scalar_text(value).is_some_and(|text| pattern.is_match(&text));

            (!passes).then(|| message("regex", &[]))
        }
        Rule::RequiredIf(other, values) => {
            let other_value = data.get(*other).unwrap_or(&Value::Null);

            let required = match other_value {
                Value::Bool(flag) => values.iter().any(|value| match value.as_str() {
                    "true" | "1" => *flag,
                    "false" | "0" => !*flag,
                    _ => false,
                }),
                Value::Null => values.iter().any(|value| value == "null"),
                other_value => {
                    let text = php_string(other_value);
                    values.iter().any(|value| loosely_equal_strings(&text, value))
                }
            };

            if !required || is_filled(value) {
                return None;
            }

            let other_name = displayable_attribute(other);
            let shown = match other_value {
                Value::Bool(true) => "true".to_owned(),
                Value::Bool(false) => "false".to_owned(),
                Value::Null => "empty".to_owned(),
                other_value => php_string(other_value),
            };

            Some(message("required_if", &[("other", &other_name), ("value", &shown)]))
        }
        Rule::Object {
            passes, message: key, ..
        } => {
            let text = php_string(value);

            (!passes(&text)).then(|| trans(key, &[("attribute", name.as_str())]))
        }
        Rule::Integer => (!is_integer(value)).then(|| message("integer", &[])),
        Rule::Url => (!value.as_str().is_some_and(is_url)).then(|| message("url", &[])),
        Rule::Date => {
            let passes = scalar_text(value)
                .and_then(|text| date_parts(&text))
                .is_some_and(|parts| Date::new(parts.year, parts.month, parts.day).is_ok());

            (!passes).then(|| message("date", &[]))
        }
        Rule::AfterOrEqual(other) => {
            let other_value = data.get(other).unwrap_or(&Value::Null);
            let passes = scalar_text(value).is_some_and(|text| {
                let date =
                    date_timestamp(other).or_else(|| scalar_text(other_value).and_then(|other| date_timestamp(&other)));

                // `$first >= $second`, where PHP compares a missing date (`null`) as `false`.
                match (date_timestamp(&text), date) {
                    (Some(first), Some(second)) => first >= second,
                    (_, None) => true,
                    (None, Some(_)) => false,
                }
            });

            (!passes).then(|| message("after_or_equal", &[("date", &displayable_attribute(other))]))
        }
        Rule::Lt(other) => {
            let compared = data.get(other).unwrap_or(&Value::Null);
            let passes = if is_numeric(value) && is_numeric(compared) {
                number(value) < number(compared)
            } else if std::mem::discriminant(value) == std::mem::discriminant(compared) {
                size(value, numeric).0 < size(compared, numeric).0
            } else {
                false
            };

            (!passes).then(|| {
                let (_, kind) = size(value, numeric);
                let shown = if compared.is_null() {
                    other.clone()
                } else {
                    php_string(&serde_json::json!(size(compared, numeric).0))
                };

                message(&format!("lt.{kind}"), &[("value", &shown)])
            })
        }
        Rule::Pattern(pattern) => {
            let passes = pattern
                .as_ref()
                .zip(scalar_text(value))
                .is_some_and(|(pattern, text)| pattern.is_match(&text));

            (!passes).then(|| message("regex", &[]))
        }
        Rule::Closure { passes, message } => (!passes).then(|| {
            message
                .replace(":attribute", &name)
                .replace(":Attribute", &crate::support::php::ucfirst(&name))
                .replace(":ATTRIBUTE", &name.to_uppercase())
        }),
    }
}

/// `getDisplayableAttribute()`: the column with its underscores as spaces, unless the language
/// files name it.
fn displayable_attribute(attribute: &str) -> String {
    let key = format!("validation.attributes.{attribute}");
    let named = trans(&key, &[]);

    if named != key {
        return named;
    }

    attribute.replace('_', " ")
}

/// `validateRequired()`.
fn is_filled(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
        _ => true,
    }
}

/// PHP's `is_numeric()`.
pub fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(text) => is_numeric_text(text),
        _ => false,
    }
}

pub fn is_numeric_text(text: &str) -> bool {
    static NUMERIC: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^[ \t\n\r\x0B\x0C]*[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?[ \t\n\r\x0B\x0C]*$")
            .expect("valid pattern")
    });

    NUMERIC.is_match(text)
}

/// A numeric value as a number.
fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        other => php_string(other).trim().parse().unwrap_or_default(),
    }
}

/// `filter_var($value, FILTER_VALIDATE_INT) !== false`.
fn is_integer(value: &Value) -> bool {
    static INTEGER: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[ \t\n\r\x0B]*[+-]?(0|[1-9]\d*)[ \t\n\r\x0B]*$").expect("valid pattern"));

    match value {
        Value::Number(number) => number.as_i64().is_some(),
        Value::Bool(flag) => *flag,
        Value::String(text) => INTEGER.is_match(text) && text.trim().parse::<i64>().is_ok(),
        _ => false,
    }
}

/// `Str::isUrl($value)`: a scheme, an optional login, a domain name, IPv4 or bracketed IPv6
/// address, an optional port, then the path, query and fragment characters a URL may hold.
pub fn is_url(text: &str) -> bool {
    static URL: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?ix)^
            [a-z][a-z0-9+.\-]*://
            (((?:[_.\pL\pN-]|%[0-9A-Fa-f]{2})+:)?((?:[_.\pL\pN-]|%[0-9A-Fa-f]{2})+)@)?
            (
                ([\pL\pN\pS\-_.])+(\.?([\pL\pN]|xn--[\pL\pN-]+)+\.?)
                |
                \d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}
                |
                \[[0-9a-f:.]+\]
            )
            (:[0-9]+)?
            (?:/(?:[\pL\pN\-._~!$&'()*+,;=:@]|%[0-9A-Fa-f]{2})*)*
            (?:\?(?:[\pL\pN\-._~!$&'\[\]()*+,;=:@/?]|%[0-9A-Fa-f]{2})*)?
            (?:\#(?:[\pL\pN\-._~!$&'()*+,;=:@/?]|%[0-9A-Fa-f]{2})*)?
            $",
        )
        .expect("valid pattern")
    });

    URL.is_match(text)
}

/// The parts of a date `strtotime` reads and `date_parse` splits: `Y-m-d`, `Y/m/d`, `m/d/Y`,
/// `d-m-Y` or `d.m.Y`, optionally followed by a time.
struct DateParts {
    year: i16,
    month: i8,
    day: i8,
    hour: i8,
    minute: i8,
    second: i8,
}

fn date_parts(text: &str) -> Option<DateParts> {
    static ISO: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^(\d{4})[-/](\d{1,2})[-/](\d{1,2})$").expect("valid pattern"));
    static AMERICAN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^(\d{1,2})/(\d{1,2})/(\d{4})$").expect("valid pattern"));
    static EUROPEAN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^(\d{1,2})[-.](\d{1,2})[-.](\d{4})$").expect("valid pattern"));
    static TIME: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^(\d{1,2}):(\d{2})(?::(\d{2})(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2})?$").expect("valid pattern")
    });

    let text = text.trim();
    let (date, time) = match text.split_once(['T', ' ']) {
        Some((date, time)) => (date, Some(time.trim())),
        None => (text, None),
    };

    let (year, month, day) = if let Some(captures) = ISO.captures(date) {
        (
            captures[1].parse().ok()?,
            captures[2].parse().ok()?,
            captures[3].parse().ok()?,
        )
    } else if let Some(captures) = AMERICAN.captures(date) {
        (
            captures[3].parse().ok()?,
            captures[1].parse().ok()?,
            captures[2].parse().ok()?,
        )
    } else {
        let captures = EUROPEAN.captures(date)?;

        (
            captures[3].parse().ok()?,
            captures[2].parse().ok()?,
            captures[1].parse().ok()?,
        )
    };

    let (hour, minute, second) = match time {
        Some(time) => {
            let captures = TIME.captures(time)?;

            (
                captures[1].parse().ok()?,
                captures[2].parse().ok()?,
                captures.get(3).map_or(Some(0), |second| second.as_str().parse().ok())?,
            )
        }
        None => (0, 0, 0),
    };

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 24 || minute > 59 || second > 59 {
        return None;
    }

    Some(DateParts {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

/// `Date::parse($value)`, as the date comparisons read a value: a day past the month's end runs
/// into the next month, and `strtotime`'s relative days are known.
fn date_timestamp(text: &str) -> Option<laravel::time::civil::DateTime> {
    let today = php::now().date();

    let date = match text.trim().to_lowercase().as_str() {
        "today" | "midnight" => return Some(today.at(0, 0, 0, 0)),
        "now" => return Some(php::now().datetime()),
        "tomorrow" => return today.tomorrow().ok().map(|day| day.at(0, 0, 0, 0)),
        "yesterday" => return today.yesterday().ok().map(|day| day.at(0, 0, 0, 0)),
        _ => date_parts(text)?,
    };

    Date::new(date.year, date.month, 1)
        .ok()?
        .checked_add(laravel::time::Span::new().days(i64::from(date.day) - 1))
        .ok()?
        .at(0, 0, 0, 0)
        .checked_add(
            laravel::time::Span::new()
                .hours(i64::from(date.hour))
                .minutes(i64::from(date.minute))
                .seconds(i64::from(date.second)),
        )
        .ok()
}

/// `getSize()`: a number of a numeric column, else the length of the text, with the kind of size
/// the message names.
fn size(value: &Value, numeric: bool) -> (f64, &'static str) {
    if numeric && is_numeric(value) {
        let number = match value {
            Value::Number(number) => number.as_f64().unwrap_or_default(),
            other => php_string(other).trim().parse().unwrap_or_default(),
        };

        return (number, "numeric");
    }

    if let Value::Array(items) = value {
        return (items.len() as f64, "array");
    }

    (php_string(value).chars().count() as f64, "string")
}

/// PHP 8's `==` between two strings: numerically when both are numbers.
fn loosely_equal_strings(left: &str, right: &str) -> bool {
    if is_numeric_text(left) && is_numeric_text(right) {
        return left.trim().parse::<f64>().ok() == right.trim().parse::<f64>().ok();
    }

    left == right
}

/// A string or number, as the date and pattern rules read one.
fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) => Some(php_string(value)),
        _ => None,
    }
}

/// `DateTime::createFromFormat('!'.$format, $value)` whose result formats back to the value:
/// only a date written exactly in the format.
fn parse_exact_date(format: &str, text: &str) -> Option<Date> {
    let date = parse_date(Some(format), text)?;

    (php_format(format, date) == text).then_some(date)
}

/// A date read with `format` (letting the day and month overflow, as `createFromFormat` does), or
/// the relative dates `strtotime` knows when there is no format.
fn parse_date(format: Option<&str>, text: &str) -> Option<Date> {
    let today = php::now().date();

    match format {
        Some("Y-m-d") => {
            static PATTERN: LazyLock<regex::Regex> =
                LazyLock::new(|| regex::Regex::new(r"^(\d{1,4})-(\d{1,2})-(\d{1,2})$").expect("valid pattern"));

            let captures = PATTERN.captures(text)?;
            let year: i16 = captures[1].parse().ok()?;
            let month: i64 = captures[2].parse().ok()?;
            let day: i64 = captures[3].parse().ok()?;

            Date::new(year, 1, 1)
                .ok()?
                .checked_add(laravel::time::Span::new().months(month - 1))
                .ok()?
                .checked_add(laravel::time::Span::new().days(day - 1))
                .ok()
        }
        Some(_) => None,
        None => match text.trim().to_lowercase().as_str() {
            "today" | "midnight" => Some(today),
            "tomorrow" => today.tomorrow().ok(),
            "yesterday" => today.yesterday().ok(),
            other => parse_date(Some("Y-m-d"), other),
        },
    }
}

fn php_format(format: &str, date: Date) -> String {
    match format {
        "Y-m-d" => format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day()),
        _ => String::new(),
    }
}

/// The `email` rule (`RFCValidation`): a local part and a domain an address may have.
pub fn is_email(text: &str) -> bool {
    static LOCAL: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"^(?:[A-Za-z0-9!#$%&'*+/=?^_`{|}~\x{80}-\x{10FFFF}-]+(?:\.[A-Za-z0-9!#$%&'*+/=?^_`{|}~\x{80}-\x{10FFFF}-]+)*|"(?:[^"\\\r\n]|\\.)*")$"#)
            .expect("valid pattern")
    });
    static DOMAIN: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^(?:\[[^\[\]\\]*\]|(?:[A-Za-z0-9\x{80}-\x{10FFFF}](?:[A-Za-z0-9\x{80}-\x{10FFFF}-]{0,61}[A-Za-z0-9\x{80}-\x{10FFFF}])?)(?:\.(?:[A-Za-z0-9\x{80}-\x{10FFFF}](?:[A-Za-z0-9\x{80}-\x{10FFFF}-]{0,61}[A-Za-z0-9\x{80}-\x{10FFFF}])?))*)$")
            .expect("valid pattern")
    });

    let Some((local, domain)) = text.rsplit_once('@') else {
        return false;
    };

    !local.is_empty() && local.len() <= 64 && domain.len() <= 255 && LOCAL.is_match(local) && DOMAIN.is_match(domain)
}
