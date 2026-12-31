//! `$this->validate(request(), [...])` and Form Request rules as Bagisto's controllers write them:
//! Laravel's string rules (`required|integer|exists:products,id`) checked against the request's
//! input, with Laravel's messages (`validation.*`). The storefront's forms take free-form input
//! (`qty.*`, `bundle_options.*`, address arrays), so the rules apply to the input as JSON.

use std::path::Path;
use std::sync::LazyLock;

use laravel::db::{self, col};
use laravel::http::{Request, UploadedFile};
use laravel::validation::{Field, InputValue, InvalidInput, RuleError, ValidationRule};
use regex::Regex;
use serde_json::{Map, Value};

use crate::http::input::Submitted;
use crate::support::core::sanitizer::mime_type;
use crate::support::php;
use crate::support::translator::trans;

/// Validates the input against `(attribute, rules)` pairs, failing with Laravel's messages.
pub async fn validate(input: &Value, rules: &[(&str, &str)]) -> laravel::Result<()> {
    let errors = check(input, rules, &[]).await?;
    if errors.is_empty() {
        return Ok(());
    }
    Err(errors.into())
}

/// Like [`validate`], with custom messages keyed `attribute.rule`.
pub async fn validate_with_messages(
    input: &Value,
    rules: &[(&str, &str)],
    messages: &[(&str, String)],
) -> laravel::Result<()> {
    let errors = check(input, rules, messages).await?;
    if errors.is_empty() {
        return Ok(());
    }
    Err(errors.into())
}

/// The errors the rules find in the input.
pub async fn check(
    input: &Value,
    rules: &[(&str, &str)],
    messages: &[(&str, String)],
) -> laravel::Result<InvalidInput> {
    check_named(input, rules, messages, &[]).await
}

/// Like [`check`], with the names messages call attributes by (a Form Request's `attributes()`).
pub async fn check_named(
    input: &Value,
    rules: &[(&str, &str)],
    messages: &[(&str, String)],
    attributes: &[(&str, String)],
) -> laravel::Result<InvalidInput> {
    let mut errors = InvalidInput::new();

    for (pattern, rule_string) in rules {
        let rules: Vec<&str> = rule_string.split('|').filter(|rule| !rule.is_empty()).collect();

        for attribute in expand(input, pattern) {
            let value = get(input, &attribute);
            if let Some(message) =
                check_attribute(input, &attribute, pattern, value, &rules, messages, attributes).await?
            {
                errors.add(attribute, message);
            }
        }
    }

    Ok(errors)
}

/// The attributes a pattern names: `qty.*` is every key of `qty`.
fn expand(input: &Value, pattern: &str) -> Vec<String> {
    let mut attributes = vec![String::new()];

    for segment in pattern.split('.') {
        let mut next = Vec::new();
        for prefix in attributes {
            if segment == "*" {
                let parent = if prefix.is_empty() {
                    Some(input)
                } else {
                    get(input, &prefix)
                };
                match parent {
                    Some(Value::Object(map)) => next.extend(map.keys().map(|key| join(&prefix, key))),
                    Some(Value::Array(items)) => {
                        next.extend((0..items.len()).map(|key| join(&prefix, &key.to_string())))
                    }
                    _ => {}
                }
            } else {
                next.push(join(&prefix, segment));
            }
        }
        attributes = next;
    }

    attributes
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    }
}

/// `data_get($input, $attribute)`.
pub fn get<'a>(input: &'a Value, attribute: &str) -> Option<&'a Value> {
    attribute.split('.').try_fold(input, |value, segment| match value {
        Value::Object(map) => map.get(segment),
        Value::Array(items) => segment.parse::<usize>().ok().and_then(|index| items.get(index)),
        _ => None,
    })
}

/// Laravel's `validateRequired`: present and not empty.
fn is_filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(_) => true,
    }
}

const IMPLICIT: [&str; 6] = [
    "required",
    "present",
    "accepted",
    "required_if",
    "required_with",
    "required_without",
];

async fn check_attribute(
    input: &Value,
    attribute: &str,
    pattern: &str,
    value: Option<&Value>,
    rules: &[&str],
    messages: &[(&str, String)],
    attributes: &[(&str, String)],
) -> laravel::Result<Option<String>> {
    if rules.contains(&"sometimes") && value.is_none() {
        return Ok(None);
    }

    let nullable = rules.contains(&"nullable");
    let numeric = rules.iter().any(|rule| matches!(*rule, "numeric" | "integer"));
    let array = rules.contains(&"array");

    for rule in rules {
        let (name, parameters) = match rule.split_once(':') {
            Some((name, parameters)) => (name, parameters.split(',').collect::<Vec<_>>()),
            None => (*rule, Vec::new()),
        };

        let implicit = IMPLICIT.contains(&name);
        // `isValidatable`: a rule other than the implicit ones skips an absent attribute, a blank
        // string, and a null one marked `nullable`.
        if !implicit {
            match value {
                None => continue,
                Some(Value::String(text)) if text.trim().is_empty() => continue,
                Some(Value::Null) if nullable => continue,
                _ => {}
            }
        }

        let passes = match name {
            "sometimes" | "nullable" | "bail" => true,
            "required" => is_filled(value),
            "present" => value.is_some(),
            "required_if" => {
                let other = parameters.first().copied().unwrap_or_default();
                let wanted = &parameters[1.min(parameters.len())..];
                let other_value = get(input, other).map(scalar).unwrap_or_default();
                !wanted.contains(&other_value.as_str()) || is_filled(value)
            }
            "required_with" => parameters.iter().all(|other| !is_filled(get(input, other))) || is_filled(value),
            "required_without" => parameters.iter().any(|other| is_filled(get(input, other))) || is_filled(value),
            "accepted" => value.is_some_and(|value| matches!(scalar(value).as_str(), "yes" | "on" | "1" | "true")),
            "array" => matches!(value, Some(Value::Array(_)) | Some(Value::Object(_))),
            "string" => matches!(value, Some(Value::String(_))),
            "integer" => value.is_some_and(is_integer),
            "numeric" => value.is_some_and(is_numeric),
            "boolean" => value.is_some_and(|value| {
                matches!(value, Value::Bool(_)) || matches!(scalar(value).as_str(), "0" | "1" | "")
            }),
            "email" => value.is_some_and(|value| is_email(&scalar(value))),
            "in" => value.is_some_and(|value| parameters.contains(&scalar(value).as_str())),
            "not_in" => value.is_some_and(|value| !parameters.contains(&scalar(value).as_str())),
            "min" => size(value, numeric, array) >= parameters.first().and_then(|min| min.parse().ok()).unwrap_or(0.0),
            "between" => {
                let size = size(value, numeric, array);
                let bound = |index: usize| {
                    parameters
                        .get(index)
                        .and_then(|bound| bound.parse().ok())
                        .unwrap_or(0.0)
                };
                size >= bound(0) && size <= bound(1)
            }
            "gte" | "lte" => compares_size(
                input,
                name,
                value,
                parameters.first().copied().unwrap_or_default(),
                numeric,
                array,
            ),
            "url" => value.is_some_and(|value| is_url(&scalar(value))),
            "date_format" => {
                let format = rule.split_once(':').map(|(_, format)| format).unwrap_or_default();
                match value {
                    Some(value) => matches_date_format(format, &scalar(value))?,
                    None => false,
                }
            }
            "comma_separated_integer" => value.is_some_and(|value| is_comma_separated_integer(&scalar(value))),
            "core_decimal" => value.is_some_and(|value| is_core_decimal(&scalar(value))),
            // A value of the input is never an uploaded file, which `mimes` asks for.
            "mimes" => false,
            "max" => size(value, numeric, array) <= parameters.first().and_then(|max| max.parse().ok()).unwrap_or(0.0),
            "confirmed" => get(input, &format!("{attribute}_confirmation")) == value,
            "same" => get(input, parameters.first().copied().unwrap_or_default()) == value,
            "distinct" => is_distinct(input, pattern, attribute, value),
            "date" => value.is_some_and(|value| php::parse_date(&scalar(value)).is_some()),
            "before" | "after" => value.is_some_and(|value| {
                compares_dates(name, &scalar(value), parameters.first().copied().unwrap_or_default())
            }),
            "exists" => {
                let table = parameters.first().copied().unwrap_or_default();
                let column = parameters.get(1).copied().unwrap_or(attribute);
                match value {
                    Some(value) => exists(table, column, value).await?,
                    None => false,
                }
            }
            "unique" => {
                let table = parameters.first().copied().unwrap_or_default();
                let column = parameters.get(1).copied().unwrap_or(attribute);
                let except = parameters
                    .get(2)
                    .copied()
                    .filter(|except| !except.is_empty() && *except != "NULL");
                let id_column = parameters.get(3).copied().unwrap_or("id");
                match value {
                    Some(value) => {
                        !taken(
                            table,
                            column,
                            value,
                            except,
                            id_column,
                            parameters.get(4..).unwrap_or_default(),
                        )
                        .await?
                    }
                    None => true,
                }
            }
            "captcha" => {
                let response = value.map(scalar);
                crate::customer::captcha::Captcha::new()
                    .validate_response(response.as_deref())
                    .await
            }
            "regex" => value.is_some_and(|value| {
                let pattern = rule.split_once(':').map(|(_, pattern)| pattern).unwrap_or_default();
                matches_php_regex(pattern, &scalar(value))
            }),
            "phone_number" => value.is_some_and(|value| is_phone_number(&scalar(value))),
            "postcode" => value.is_some_and(|value| is_postcode(&scalar(value))),
            "address_lines" => value.is_none_or(fits_address_lines),
            "state_belongs_to_country" => {
                let country = get(input, parameters.first().copied().unwrap_or_default());
                state_belongs_to_country(country, value).await?
            }
            "vat_id" => {
                let country = get(input, parameters.first().copied().unwrap_or_default()).map(scalar);
                value.is_none_or(|value| is_valid_vat_id(&scalar(value), country.as_deref()))
            }
            other => return Err(laravel::Error::msg(format!("validation rule [{other}] is not ported"))),
        };

        if passes {
            continue;
        }

        if let Some(message) = custom_rule_message(name, &displayable_in(attribute, attributes)) {
            return Ok(Some(message));
        }

        if let Some((_, message)) = messages
            .iter()
            .find(|(key, _)| *key == format!("{pattern}.{name}") || *key == format!("{attribute}.{name}"))
        {
            return Ok(Some(message.clone()));
        }

        let display = displayable_in(attribute, attributes);
        let compared = (name == "gte" || name == "lte").then(|| {
            let other = parameters.first().copied().unwrap_or_default();
            match get(input, other) {
                Some(other_value) => format_size(size(Some(other_value), numeric, array)),
                None => displayable_in(other, attributes),
            }
        });

        return Ok(Some(message(
            name,
            &display,
            &parameters,
            value,
            numeric,
            array,
            compared.as_deref(),
            attributes,
        )));
    }

    Ok(None)
}

/// The message of a failed rule, from `validation.*`, the attribute named `display`.
#[allow(clippy::too_many_arguments)]
fn message(
    rule: &str,
    display: &str,
    parameters: &[&str],
    value: Option<&Value>,
    numeric: bool,
    array: bool,
    compared: Option<&str>,
    attributes: &[(&str, String)],
) -> String {
    let display = display.to_owned();
    let key = match rule {
        "min" | "max" | "between" | "gte" | "lte" => {
            let kind = if numeric && value.is_some_and(is_numeric) {
                "numeric"
            } else if array || matches!(value, Some(Value::Array(_)) | Some(Value::Object(_))) {
                "array"
            } else {
                "string"
            };
            format!("validation.{rule}.{kind}")
        }
        _ => format!("validation.{rule}"),
    };

    let first = parameters.first().copied().unwrap_or_default();
    let values = parameters.join(", ");
    let other = displayable_in(first, attributes);
    let second = parameters.get(1).copied().unwrap_or_default();
    let replacements: Vec<(&str, &str)> = match rule {
        "min" => vec![("attribute", &display), ("min", first)],
        "max" => vec![("attribute", &display), ("max", first)],
        "between" => vec![("attribute", &display), ("min", first), ("max", second)],
        "gte" | "lte" => vec![("attribute", &display), ("value", compared.unwrap_or(first))],
        "date_format" => vec![("attribute", &display), ("format", &values)],
        "mimes" => vec![("attribute", &display), ("values", &values)],
        "in" | "not_in" => vec![("attribute", &display), ("values", &values)],
        "before" | "after" => vec![("attribute", &display), ("date", first)],
        "same" | "required_if" | "required_with" | "required_without" => {
            vec![("attribute", &display), ("other", &other), ("values", &values)]
        }
        _ => vec![("attribute", &display)],
    };

    trans(&key, &replacements)
}

/// `validateBefore`/`validateAfter`: the value is a date strictly before (after) the parameter,
/// which `strtotime` reads (`today`, `tomorrow`, `yesterday`, `now` or a date).
fn compares_dates(rule: &str, value: &str, parameter: &str) -> bool {
    let Some(date) = php::parse_date(value) else {
        return false;
    };

    let now = php::now();
    let today = now.start_of_day().ok();
    let other = match parameter {
        "now" => Some(now),
        "today" => today,
        "tomorrow" => today.and_then(|today| today.tomorrow().ok()),
        "yesterday" => today.and_then(|today| today.yesterday().ok()),
        other => php::parse_date(other),
    };

    other.is_some_and(|other| match rule {
        "before" => date < other,
        _ => date > other,
    })
}

/// `getDisplayableAttribute`: the attribute with its underscores as spaces.
fn displayable(attribute: &str) -> String {
    attribute.replace('_', " ")
}

/// `getDisplayableAttribute` with custom attribute names: the name given, else [`displayable`].
fn displayable_in(attribute: &str, attributes: &[(&str, String)]) -> String {
    attributes
        .iter()
        .find(|(name, _)| *name == attribute)
        .map_or_else(|| displayable(attribute), |(_, display)| display.clone())
}

/// A size as PHP prints the number: without a fraction when it has none.
fn format_size(size: f64) -> String {
    if size.fract() == 0.0 {
        format!("{size:.0}")
    } else {
        size.to_string()
    }
}

/// `validateGte` and `validateLte`: the value against another attribute's, or a number. An
/// attribute missing from the input compares as `null`, of another type than any value.
fn compares_size(
    input: &Value,
    rule: &str,
    value: Option<&Value>,
    parameter: &str,
    numeric: bool,
    array: bool,
) -> bool {
    let compare = |left: f64, right: f64| if rule == "gte" { left >= right } else { left <= right };
    let parameter_is_numeric = is_numeric(&Value::String(parameter.to_owned()));

    let Some(value) = value else {
        return false;
    };

    let Some(other) = get(input, parameter).filter(|other| !other.is_null()) else {
        return parameter_is_numeric
            && is_numeric(value)
            && compare(
                size(Some(value), numeric, array),
                parameter.trim().parse().unwrap_or_default(),
            );
    };

    if parameter_is_numeric {
        return false;
    }

    if numeric && is_numeric(value) && is_numeric(other) {
        return compare(
            scalar(value).trim().parse().unwrap_or_default(),
            scalar(other).trim().parse().unwrap_or_default(),
        );
    }

    if std::mem::discriminant(value) != std::mem::discriminant(other) {
        return false;
    }

    compare(size(Some(value), numeric, array), size(Some(other), numeric, array))
}

/// Laravel's `url`: a URL with a scheme and a host.
fn is_url(value: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)^[a-z][a-z0-9+.\-]*://([^\s/?#@]+@)?([\p{L}\p{N}\-._~%]+|\[[0-9a-f:.]+\])(:\d+)?([/?#][^\s]*)?$",
        )
        .expect("the URL pattern compiles")
    });

    PATTERN.is_match(value)
}

/// Laravel's `date_format`: the value reads in the format and prints back the same. Only the
/// formats Bagisto's forms use are ported.
fn matches_date_format(format: &str, value: &str) -> laravel::Result<bool> {
    static TIME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([01]\d|2[0-3]):[0-5]\d$").expect("the time pattern compiles"));

    match format {
        "H:i" => Ok(TIME.is_match(value)),
        other => Err(laravel::Error::msg(format!("the date format [{other}] is not ported"))),
    }
}

/// `Webkul\Core\Rules\CommaSeparatedInteger`: whole numbers separated by commas.
fn is_comma_separated_integer(value: &str) -> bool {
    value
        .split(',')
        .all(|part| !part.trim().is_empty() && part.trim().bytes().all(|byte| byte.is_ascii_digit()))
}

/// `Webkul\Core\Rules\Decimal`: `/^\d*(\.\d{1,4})?$/`.
fn is_core_decimal(value: &str) -> bool {
    static PATTERN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\d*(\.\d{1,4})?$").expect("the decimal pattern compiles"));

    PATTERN.is_match(value)
}

/// A scalar as PHP compares it in `in:` and `required_if`.
fn scalar(value: &Value) -> String {
    match value {
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) => "0".to_owned(),
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `filter_var($value, FILTER_VALIDATE_INT) !== false`.
fn is_integer(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.is_i64() || number.is_u64(),
        Value::String(text) => {
            let text = text.trim();
            let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
            !digits.is_empty()
                && digits.bytes().all(|byte| byte.is_ascii_digit())
                && (digits == "0" || !digits.starts_with('0'))
        }
        Value::Bool(true) => true,
        _ => false,
    }
}

/// `is_numeric($value)`.
fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(text) => {
            let text = text.trim_start();
            !text.is_empty() && text.parse::<f64>().is_ok_and(f64::is_finite)
        }
        _ => false,
    }
}

fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.rsplit_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !text.chars().any(char::is_whitespace)
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// `getSize`: a number's value, an array's count, else the text's length.
fn size(value: Option<&Value>, numeric: bool, array: bool) -> f64 {
    match value {
        Some(Value::Array(items)) => items.len() as f64,
        Some(Value::Object(map)) => map.len() as f64,
        Some(value) if numeric && is_numeric(value) => scalar(value).trim().parse().unwrap_or_default(),
        Some(value) if !array => scalar(value).chars().count() as f64,
        _ => 0.0,
    }
}

fn is_distinct(input: &Value, pattern: &str, attribute: &str, value: Option<&Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    !expand(input, pattern)
        .iter()
        .filter(|other| other.as_str() != attribute)
        .any(|other| get(input, other).is_some_and(|other| scalar(other) == scalar(value)))
}

async fn exists(table: &str, column: &str, value: &Value) -> laravel::Result<bool> {
    let values: Vec<String> = match value {
        Value::Array(items) => items.iter().map(scalar).collect(),
        Value::Object(map) => map.values().map(scalar).collect(),
        value => vec![scalar(value)],
    };

    for value in values {
        let count = db::table(table).filter(col(column).eq(value)).count().await?;
        if count == 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

async fn taken(
    table: &str,
    column: &str,
    value: &Value,
    except: Option<&str>,
    id_column: &str,
    wheres: &[&str],
) -> laravel::Result<bool> {
    let mut query = db::table(table).filter(col(column).eq(scalar(value)));
    if let Some(except) = except {
        // PostgreSQL compares an integer key only with an integer, as PHP's PDO binds the id.
        query = match except.parse::<i64>() {
            Ok(id) => query.filter(col(id_column).ne(id)),
            Err(_) => query.filter(col(id_column).ne(except.to_owned())),
        };
    }
    // The rule's extra `column,value` pairs, as `DatabasePresenceVerifier::addWhere` reads them.
    for pair in wheres.chunks(2) {
        let [extra_column, extra_value] = pair else { break };
        query = query.filter(match *extra_value {
            "NULL" => col(*extra_column).is_null(),
            "NOT_NULL" => col(*extra_column).is_not_null(),
            negated if negated.starts_with('!') => col(*extra_column).ne(negated[1..].to_owned()),
            equal => col(*extra_column).eq(equal.to_owned()),
        });
    }
    Ok(query.count().await? > 0)
}

/// The request input as the validator reads it: the body and query string merged.
pub fn input_value(input: Map<String, Value>) -> Value {
    Value::Object(input)
}

/// The messages of the rule objects Bagisto's requests use (`$fail(..)->translate()`).
/// `attribute` is the name the message calls the attribute by.
fn custom_rule_message(rule: &str, attribute: &str) -> Option<String> {
    let attribute = attribute.to_owned();
    Some(match rule {
        "phone_number" => trans("core::validation.phone-number", &[("attribute", &attribute)]),
        "comma_separated_integer" => trans("core::validation.comma-separated-integer", &[("attribute", &attribute)]),
        "core_decimal" => trans("core::validation.decimal", &[("attribute", &attribute)]),
        "postcode" => trans("core::validation.postcode", &[("attribute", &attribute)]),
        "address_lines" => trans("validation.max.string", &[("attribute", &attribute), ("max", "255")]),
        "state_belongs_to_country" => trans("validation.in", &[("attribute", &attribute)]),
        "vat_id" => trans(
            "customer::app.validations.vat-id.invalid-format",
            &[("attribute", &attribute)],
        ),
        _ => return None,
    })
}

/// `Webkul\Core\Rules\PhoneNumber`: `/^\+?[\s(]*\d[\d\s.\-()]*$/`.
fn is_phone_number(value: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\+?[ \t\n\r\x0B\x0C(]*\d[\d \t\n\r\x0B\x0C.\-()]*\n?$").expect("a valid pattern")
    });
    PATTERN.is_match(value)
}

/// `Webkul\Core\Rules\PostCode`: `/^[a-zA-Z0-9][a-zA-Z0-9\s-]*[a-zA-Z0-9]$/`.
/// `regex:/pattern/flags`: PHP's `preg_match` of a delimited pattern.
fn matches_php_regex(pattern: &str, value: &str) -> bool {
    php::regex(pattern).is_some_and(|regex| regex.is_match(value))
}

fn is_postcode(value: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[a-zA-Z0-9][a-zA-Z0-9 \t\n\r\x0B\x0C-]*[a-zA-Z0-9]\n?$").expect("a valid pattern")
    });
    PATTERN.is_match(value)
}

/// `Webkul\Core\Rules\AddressLines`: the lines joined one per line fit the address column.
fn fits_address_lines(value: &Value) -> bool {
    let lines: Vec<String> = match value {
        Value::Array(items) => items.iter().map(address_line).collect(),
        Value::Object(map) => map.values().map(address_line).collect(),
        _ => return true,
    };

    lines.join("\n").chars().count() <= 255
}

fn address_line(line: &Value) -> String {
    match line {
        Value::Array(_) | Value::Object(_) | Value::Null => String::new(),
        other => scalar(other),
    }
}

/// `Webkul\Core\Rules\StateBelongsToCountry`: a state code of the country, for a country with a
/// state list.
async fn state_belongs_to_country(country: Option<&Value>, value: Option<&Value>) -> laravel::Result<bool> {
    let Some(Value::String(country)) = country else {
        return Ok(true);
    };
    if country.trim().is_empty() || !is_filled(value) {
        return Ok(true);
    }

    let codes: Vec<String> = db::table("country_states")
        .filter(col("country_code").eq(country.trim().to_uppercase()))
        .pluck("code")
        .await?;

    if codes.is_empty() {
        return Ok(true);
    }

    let normalize = |code: &str| code.trim().to_lowercase();

    Ok(match value {
        Some(Value::String(state)) => codes.iter().any(|code| normalize(code) == normalize(state)),
        _ => false,
    })
}

/// `Webkul\Customer\Rules\VatValidator::validate`: the number matches its country's format, the
/// country taken from its first two letters, else the form's.
fn is_valid_vat_id(vat_number: &str, form_country: Option<&str>) -> bool {
    let cleaned = vat_number
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_uppercase();

    let (country, number) = if cleaned.len() >= 2 {
        (&cleaned[..2], &cleaned[2..])
    } else {
        (cleaned.as_str(), "")
    };

    let (pattern, number) = match vat_pattern(country) {
        Some(pattern) => (pattern, number),
        None => {
            let Some(pattern) = form_country.filter(|country| !country.is_empty()).and_then(vat_pattern) else {
                return true;
            };
            (pattern, cleaned.as_str())
        }
    };

    Regex::new(&format!("^(?:{pattern})\n?$")).is_ok_and(|regex| regex.is_match(number))
}

/// `VatValidator::$pattern_expression`.
fn vat_pattern(country: &str) -> Option<&'static str> {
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

// Rules the admin forms use, for the framework's validator.

/// Laravel's `image:allow_svg`: `image`, with SVG allowed.
pub struct ImageAllowSvg;

/// The extensions of the text formats finfo tells apart from plain text, kept as a text file's
/// guessed extension.
const TEXT_EXTENSIONS: [&str; 10] = ["txt", "csv", "tsv", "json", "xml", "html", "htm", "md", "yaml", "yml"];

/// `validateImage`'s extensions, `svg` aside.
const IMAGE_EXTENSIONS: [&str; 9] = ["jpg", "jpeg", "png", "gif", "bmp", "webp", "avif", "heic", "heif"];

impl ValidationRule for ImageAllowSvg {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let mut extensions = IMAGE_EXTENSIONS.to_vec();
        extensions.push("svg");

        match field.value.map(Submitted::of) {
            Some(Submitted::File(file)) if file_matches_mimes(&extensions, file).await? => Ok(()),
            _ => Err(field.reject(trans("validation.image", &[]))),
        }
    }
}

/// Laravel's `max:N` on a field without a numeric rule: a string or a number at most `N`
/// characters long, as PHP casts it to a string.
pub struct MaxText(pub usize);

impl ValidationRule for MaxText {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let length = match field.value.map(Submitted::of) {
            Some(Submitted::String(text)) => text.chars().count(),
            Some(Submitted::Number(number)) => number.to_string().chars().count(),
            _ => return Ok(()),
        };

        if length > self.0 {
            let max = self.0.to_string();
            return Err(field.reject(trans("validation.max.string", &[("max", &max)])));
        }

        Ok(())
    }
}

/// Laravel's `boolean`: `true`, `false`, `0`, `1`, `"0"` or `"1"`.
pub struct Boolean;

impl ValidationRule for Boolean {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let accepted = match field.value.map(Submitted::of) {
            None | Some(Submitted::Bool(_)) => true,
            Some(Submitted::Number(number)) => matches!(number.to_string().as_str(), "0" | "1"),
            Some(Submitted::String(text)) => matches!(text, "0" | "1"),
            Some(_) => false,
        };

        if accepted {
            Ok(())
        } else {
            Err(field.reject(trans("validation.boolean", &[])))
        }
    }
}

/// Laravel's `numeric`: a number, or text PHP's `is_numeric` reads as one.
pub struct Numeric;

impl ValidationRule for Numeric {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let numeric = match field.value.map(Submitted::of) {
            None | Some(Submitted::Null | Submitted::Number(_)) => true,
            Some(Submitted::String(text)) => crate::support::php::is_numeric(text),
            Some(_) => false,
        };

        if numeric {
            Ok(())
        } else {
            Err(field.reject(trans("validation.numeric", &[])))
        }
    }
}

/// Laravel's `array`: a list or a keyed object.
pub struct IsArray;

impl ValidationRule for IsArray {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            None | Some(Submitted::Null | Submitted::Array(_) | Submitted::Object(_)) => Ok(()),
            Some(_) => Err(field.reject(trans("validation.array", &[]))),
        }
    }
}

/// Laravel's `mimetypes:...`: an uploaded file of one of these MIME types.
///
/// Laravel reads the type from the file's contents. Text formats carry nothing to detect them
/// by, so a file whose contents name no type is read by the type its upload declared, as
/// Laravel's testing files report theirs, and otherwise as XML or plain text by its first bytes.
pub struct MimeTypes(pub &'static [&'static str]);

impl ValidationRule for MimeTypes {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        validate_mime_types(field, self.0).await
    }
}

/// [`MimeTypes`] over a list read at run time, such as `mimetypes:` followed by a configured
/// value.
pub struct ConfiguredMimeTypes(pub Vec<String>);

impl ValidationRule for ConfiguredMimeTypes {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let types: Vec<&str> = self.0.iter().map(String::as_str).collect();

        validate_mime_types(field, &types).await
    }
}

async fn validate_mime_types(field: &Field<'_>, types: &[&str]) -> Result<(), RuleError> {
    let reject = || field.reject(trans("validation.mimetypes", &[("values", &types.join(", "))]));

    let Some(file) = field.value.and_then(InputValue::as_file) else {
        return Err(reject());
    };

    let detected = detected_mime_type(file).await.map_err(|_| reject())?;

    if types.contains(&detected.as_str()) {
        Ok(())
    } else {
        Err(reject())
    }
}

/// `UploadedFile::getMimeType()`: the type finfo reads from the contents, never the one the browser
/// claims.
pub async fn detected_mime_type(file: &UploadedFile) -> laravel::Result<String> {
    // The whole file, not the framework's first 8 KB: an Excel 97 workbook names itself in its
    // compound file's directory, and an Office Open XML one in a zip entry, often further in.
    let contents = file.bytes().await?;

    if let Some(kind) = infer::get(&contents) {
        return Ok(kind.mime_type().to_owned());
    }

    let sniffed = match mime_type(&contents).as_str() {
        "image/svg+xml" => "image/svg+xml".to_owned(),
        _ => text_mime_type(&contents),
    };

    Ok(match file.client_content_type() {
        // finfo names some text formats, CSV among them, more closely than plain text.
        Some(client) if sniffed == "text/plain" && client.starts_with("text/") => client.to_owned(),
        // Contents that show no type at all, as a test's fake file, are taken for the type they
        // were sent as, the way `UploadedFile::fake()->create($name, $kb, $mime)` reports it.
        Some(client) if sniffed == "application/octet-stream" => client.to_owned(),
        _ => sniffed,
    })
}

/// What `finfo` reads text contents as: XML when they open with a declaration, plain text when
/// they are valid UTF-8, and a stream of bytes otherwise.
fn text_mime_type(contents: &[u8]) -> String {
    let Ok(text) = std::str::from_utf8(contents) else {
        return "application/octet-stream".to_owned();
    };

    if contents.contains(&0) {
        return "application/octet-stream".to_owned();
    }

    if text.trim_start().starts_with("<?xml") {
        "text/xml".to_owned()
    } else if text.is_empty() {
        "application/x-empty".to_owned()
    } else {
        "text/plain".to_owned()
    }
}

/// Laravel's `mimes:...`: an uploaded file whose contents are of one of these extensions, never a
/// PHP script by its client name unless `php` is allowed.
pub struct Mimes(pub &'static [&'static str]);

const PHP_EXTENSIONS: [&str; 8] = ["php", "php3", "php4", "php5", "php7", "php8", "phtml", "phar"];

impl Mimes {
    /// Whether the upload passes `mimes:...`: its contents are of one of the extensions, and its
    /// client name is no PHP script unless `php` is allowed.
    pub async fn matches(&self, file: &UploadedFile) -> laravel::Result<bool> {
        file_matches_mimes(self.0, file).await
    }
}

/// `mimes:...` with extensions known only at run time, as a configuration field declares them.
///
/// Laravel guesses the extension from the type of the contents (`guessExtension()`), while its
/// testing files report the type their name gives. Both have to be allowed here: the contents'
/// type when they show one (an SVG by its root element, as fileinfo reads it), and the type of
/// the name the upload was sent under, when it has an extension. Contents that show no type
/// (plain text) are taken for what their name says.
pub async fn file_matches_mimes(extensions: &[&str], file: &UploadedFile) -> laravel::Result<bool> {
    let client_extension = Path::new(file.client_name())
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.trim().to_lowercase())
        .filter(|extension| !extension.is_empty());

    if !extensions.contains(&"php")
        && client_extension
            .as_deref()
            .is_some_and(|extension| PHP_EXTENSIONS.contains(&extension))
    {
        return Ok(false);
    }

    let mut allowed = extensions.to_vec();
    if allowed.contains(&"jpg") || allowed.contains(&"jpeg") {
        allowed.extend(["jpg", "jpeg"]);
    }

    let contents = file.bytes().await?;
    let guessed = match infer::get(&contents) {
        Some(kind) => Some(kind.extension().to_owned()),
        None => match mime_type(&contents).as_str() {
            "image/svg+xml" => Some("svg".to_owned()),
            // finfo reads plain text as text, whichever binary format the file's name claims.
            "text/plain"
                if !client_extension
                    .as_deref()
                    .is_some_and(|extension| TEXT_EXTENSIONS.contains(&extension)) =>
            {
                Some("txt".to_owned())
            }
            _ => client_extension.clone(),
        },
    };

    let is_allowed = |extension: &Option<String>| {
        extension
            .as_deref()
            .is_some_and(|extension| allowed.contains(&extension))
    };

    Ok(is_allowed(&guessed) && (client_extension.is_none() || is_allowed(&client_extension)))
}

impl ValidationRule for Mimes {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let reject = || field.reject(trans("validation.mimes", &[("values", &self.0.join(", "))]));

        let Some(file) = field.value.and_then(InputValue::as_file) else {
            return Err(reject());
        };

        if self.matches(file).await? {
            Ok(())
        } else {
            Err(reject())
        }
    }
}

/// Laravel's `image`: an uploaded JPEG, PNG, GIF, BMP, WebP, AVIF or HEIC image, as `mimes`
/// reads it.
pub struct Image;

impl Image {
    /// Whether the upload passes `image`.
    pub async fn matches(file: &UploadedFile) -> laravel::Result<bool> {
        Mimes(&IMAGE_EXTENSIONS).matches(file).await
    }
}

impl ValidationRule for Image {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            Some(Submitted::File(file)) if Self::matches(file).await? => Ok(()),
            _ => Err(field.reject(trans("validation.image", &[]))),
        }
    }
}

/// Blank values of these fields, left out before a typed form reads them: Laravel skips every
/// rule but the implicit ones on an empty string, where a typed number, date, enum or upload
/// refuses to decode it. A form sends them for an untouched input, and a media control's hidden
/// `name[]` field for nothing picked. The handlers' `request()` input keeps them.
pub fn forget_blank_fields(request: &mut Request, fields: &[&str]) {
    fn is_empty(value: &Value) -> bool {
        value.is_null() || value.as_str() == Some("")
    }

    let fields: Vec<String> = fields.iter().map(|field| (*field).to_owned()).collect();

    request.transform_input(move |input| {
        for field in &fields {
            match input.get_mut(field) {
                Some(Value::Array(entries)) => entries.retain(|entry| !is_empty(entry)),
                Some(Value::Object(entries)) => entries.retain(|_, entry| !is_empty(entry)),
                Some(value) if is_empty(value) => {
                    input.remove(field);
                }
                _ => {}
            }
        }
    });
}
