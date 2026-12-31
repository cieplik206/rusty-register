//! `Webkul\Admin\Http\Controllers\Marketing\Promotions`, and the Laravel rules their requests use
//! as PHP reads them.

pub mod cart_rule_coupons;
pub mod cart_rules;
pub mod catalog_rules;

use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};
use serde_json::{Map, Value};

use crate::http::input::Submitted;
use crate::models::customer::CustomerGroup;
use crate::support::php;
use crate::support::translator::trans;

/// A scalar input as PHP casts it to a string; `None` for lists, objects and files.
fn scalar_text(value: &InputValue) -> Option<String> {
    match Submitted::of(value) {
        Submitted::Null => Some(String::new()),
        Submitted::Bool(flag) => Some(if flag { "1" } else { "" }.to_owned()),
        Submitted::Number(number) => Some(number.to_string()),
        Submitted::String(text) => Some(text.to_owned()),
        _ => None,
    }
}

/// Laravel's `numeric`: PHP's `is_numeric`.
pub struct Numeric;

impl ValidationRule for Numeric {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let numeric = match field.value.map(Submitted::of) {
            None => return Ok(()),
            Some(Submitted::Number(_)) => true,
            Some(Submitted::String(text)) => is_numeric(text),
            Some(_) => false,
        };

        if numeric {
            Ok(())
        } else {
            Err(field.reject(trans("validation.numeric", &[])))
        }
    }
}

/// PHP's `is_numeric($text)`: a decimal or exponent number, with leading (and trailing)
/// whitespace allowed.
fn is_numeric(text: &str) -> bool {
    let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let text = text.trim_end_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);

    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || matches!(character, '.' | '-' | '+' | 'e' | 'E'))
        && text.parse::<f64>().is_ok_and(f64::is_finite)
}

/// Laravel's `date`: a value `strtotime` reads.
pub struct PhpDate;

impl ValidationRule for PhpDate {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value else {
            return Ok(());
        };

        match scalar_text(value) {
            Some(text) if php::parse_date(&text).is_some() => Ok(()),
            _ => Err(field.reject(trans("validation.date", &[]))),
        }
    }
}

/// Laravel's `after_or_equal:other`: on or after the other field's date. A blank or unreadable
/// other date compares as `false`, which every date is after.
pub struct AfterOrEqualField(pub &'static str);

impl ValidationRule for AfterOrEqualField {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(date) = field
            .value
            .and_then(scalar_text)
            .and_then(|text| php::parse_date(&text))
        else {
            return Ok(());
        };

        let Some(other) = field
            .get(self.0)
            .and_then(scalar_text)
            .and_then(|text| php::parse_date(&text))
        else {
            return Ok(());
        };

        if date.timestamp() >= other.timestamp() {
            Ok(())
        } else {
            Err(field.reject(Message::new(trans("validation.after_or_equal", &[])).with("date", self.0)))
        }
    }
}

/// Laravel's `required_if:other,value,...` as Bagisto writes it (`required_if:other,==,0`, so `==`
/// is one of the values): required when the other field loosely equals one of them. A boolean or
/// `null` other field is compared strictly, so it never matches.
pub struct RequiredIfLoose {
    pub other: &'static str,
    pub values: &'static [&'static str],
}

impl RequiredIfLoose {
    /// Whether the other field, as `in_array` compares it, is one of the values. Pass the text of
    /// a number or string field, and `None` for anything else.
    pub fn applies(&self, other: Option<String>) -> bool {
        other.is_some_and(|other| self.values.iter().any(|value| loosely_equal(&other, value)))
    }
}

/// PHP 8's `==` of two strings: numerically when both are numeric, else byte for byte.
pub fn loosely_equal(left: &str, right: &str) -> bool {
    if is_numeric(left) && is_numeric(right) {
        return left.trim().parse::<f64>().ok() == right.trim().parse::<f64>().ok();
    }

    left == right
}

/// Laravel's `blank()` of a submitted value: missing, `null`, blank text or an empty list.
pub fn is_blank(value: Option<&InputValue>) -> bool {
    match value.map(Submitted::of) {
        None | Some(Submitted::Null) => true,
        Some(Submitted::String(text)) => text.trim().is_empty(),
        Some(Submitted::Array(items)) => items.is_empty(),
        Some(_) => false,
    }
}

impl ValidationRule for RequiredIfLoose {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let other = field.get(self.other);
        let other_text = match other.map(Submitted::of) {
            Some(Submitted::Number(number)) => Some(number.to_string()),
            Some(Submitted::String(text)) => Some(text.to_owned()),
            _ => None,
        };

        if !self.applies(other_text) || !is_blank(field.value) {
            return Ok(());
        }

        let value = other.and_then(scalar_text).unwrap_or_default();

        Err(field.reject(
            Message::new(trans("validation.required_if", &[]))
                .with("other", self.other.replace('_', " "))
                .with("value", value),
        ))
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// `$request->all()`.
pub fn request_all() -> Value {
    Value::Object(crate::support::core::current().request().input.clone())
}

/// The data the rule forms share: `$customerGroupRepository->all()` and the repository's
/// `getConditionAttributes()`.
async fn form_data(condition_attributes: Value) -> laravel::Result<Map<String, Value>> {
    let mut data = Map::new();

    data.insert(
        "customerGroups".to_owned(),
        serde_json::to_value(CustomerGroup::query().get().await?)?,
    );
    data.insert("conditionAttributes".to_owned(), condition_attributes);

    Ok(data)
}
