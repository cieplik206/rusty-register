//! Ports of `Webkul\DataGrid\Column`, its column types (`Webkul\DataGrid\ColumnTypes\*`) and the
//! DataGrid enums.

use std::fmt;
use std::sync::Arc;

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, Condition, Expr, col};
use laravel::time::civil::DateTime;
use laravel::time::tz::TimeZone;
use laravel::time::{ToSpan, Unit, ZonedDateTime};
use serde_json::{Map, Value, json};

use crate::support::php;
use crate::support::translator::trans;

const DATE_TIME: &str = "%Y-%m-%d %H:%M:%S";

/// A grid row, as the query returns it (`stdClass`).
pub type Row = Map<String, Value>;

/// A closure a column formats its value with (`closure`).
pub type RowClosure = Arc<dyn Fn(&Row) -> Value + Send + Sync>;

/// Filterable options given as a closure, resolved when the column is built.
pub type OptionsClosure = Arc<dyn Fn() -> Vec<Value> + Send + Sync>;

/// What `addColumn` and `Column::resolveType` take: the PHP column array's plain keys
/// (`index`, `label`, `type`, `searchable`, `filterable`, `filterable_type`, `filterable_options`,
/// `allow_multiple_values`, `sortable`, `exportable`, `visibility`), and its closures. A date
/// column holds moments in UTC unless `local_time` says its values are the shop's own clock.
#[derive(Clone, Default)]
pub struct ColumnDefinition {
    pub attributes: Map<String, Value>,
    pub closure: Option<RowClosure>,
    pub filterable_options: Option<OptionsClosure>,
}

impl ColumnDefinition {
    /// A definition holding the keys of a JSON object.
    pub fn new(attributes: Value) -> Self {
        Self {
            attributes: match attributes {
                Value::Object(map) => map,
                _ => Map::new(),
            },
            closure: None,
            filterable_options: None,
        }
    }

    /// `'closure' => fn ($row) => ...`.
    pub fn closure(mut self, closure: impl Fn(&Row) -> Value + Send + Sync + 'static) -> Self {
        self.closure = Some(Arc::new(closure));
        self
    }

    /// `'filterable_options' => fn () => [...]`.
    pub fn filterable_options_using(mut self, options: impl Fn() -> Vec<Value> + Send + Sync + 'static) -> Self {
        self.filterable_options = Some(Arc::new(options));
        self
    }
}

/// `ColumnTypeEnum`, and the column class each type resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    /// `string`, resolved to `ColumnTypes\Text`.
    Text,
    Integer,
    Decimal,
    Boolean,
    Date,
    Datetime,
    Aggregate,
}

impl ColumnType {
    /// `ColumnTypeEnum::getClassName($type)`: the column type a type name resolves to.
    pub fn class_name(type_name: &str) -> laravel::Result<Self> {
        Ok(match type_name {
            "string" => Self::Text,
            "integer" => Self::Integer,
            "decimal" => Self::Decimal,
            "boolean" => Self::Boolean,
            "date" => Self::Date,
            "datetime" => Self::Datetime,
            "aggregate" => Self::Aggregate,
            _ => return Err(InvalidColumnType(format!("Invalid column type: {type_name}")).into()),
        })
    }

    /// The type's name in error messages (`Only string and array are allowed for <name> column
    /// type.`).
    fn filter_name(self) -> &'static str {
        match self {
            Self::Text | Self::Aggregate => "text",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::Datetime => "datetime",
        }
    }
}

/// `FilterTypeEnum`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterType {
    Dropdown,
    DateRange,
    DatetimeRange,
}

impl FilterType {
    pub fn value(self) -> &'static str {
        match self {
            Self::Dropdown => "dropdown",
            Self::DateRange => "date_range",
            Self::DatetimeRange => "datetime_range",
        }
    }
}

/// `DateRangeOptionEnum`: the named ranges a date filter offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateRangeOption {
    Today,
    Yesterday,
    ThisWeek,
    ThisMonth,
    LastMonth,
    LastThreeMonths,
    LastSixMonths,
    ThisYear,
}

impl DateRangeOption {
    /// `DateRangeOptionEnum::cases()`.
    pub const ALL: [Self; 8] = [
        Self::Today,
        Self::Yesterday,
        Self::ThisWeek,
        Self::ThisMonth,
        Self::LastMonth,
        Self::LastThreeMonths,
        Self::LastSixMonths,
        Self::ThisYear,
    ];

    /// `DateRangeOptionEnum::options()`: each named range with its label and its bounds, as
    /// `Y-m-d H:i:s` in the application timezone.
    pub fn options() -> Vec<Value> {
        let now = php::now();

        Self::ALL
            .iter()
            .map(|option| {
                let (from, to) = option.range(&now);
                json!({
                    "name": option.value(),
                    "label": trans(&format!("admin::app.components.datagrid.filters.date-options.{}", option.value().replace('_', "-")), &[]),
                    "from": format_date_time(&from),
                    "to": format_date_time(&to),
                })
            })
            .collect()
    }

    fn range(self, now: &ZonedDateTime) -> (ZonedDateTime, ZonedDateTime) {
        let today = start_of_day(now);
        let end_of_day = |day: &ZonedDateTime| {
            start_of_day(day)
                .checked_add(1.day())
                .and_then(|next| next.checked_sub(1.second()))
                .unwrap_or_else(|_| day.clone())
        };
        let start_of_month = |day: &ZonedDateTime| today_with(day, |date| date.first_of_month());
        let end_of_month = |day: &ZonedDateTime| end_of_day(&today_with(day, |date| date.last_of_month()));
        let months_ago = |months: i64| now.checked_sub(months.months()).unwrap_or_else(|_| now.clone());

        match self {
            Self::Today => (today.clone(), end_of_day(now)),
            Self::Yesterday => (
                today.checked_sub(1.day()).unwrap_or_else(|_| today.clone()),
                today.checked_sub(1.second()).unwrap_or_else(|_| today.clone()),
            ),
            Self::ThisWeek => {
                let offset = i64::from(now.weekday().to_monday_zero_offset());
                let monday = today.checked_sub(offset.days()).unwrap_or_else(|_| today.clone());
                let sunday = monday.checked_add(6.days()).unwrap_or_else(|_| monday.clone());
                (monday, end_of_day(&sunday))
            }
            Self::ThisMonth => (start_of_month(now), end_of_month(now)),
            Self::LastMonth => (start_of_month(&months_ago(1)), end_of_month(&months_ago(1))),
            Self::LastThreeMonths => (start_of_month(&months_ago(3)), end_of_month(&months_ago(1))),
            Self::LastSixMonths => (start_of_month(&months_ago(6)), end_of_month(&months_ago(1))),
            Self::ThisYear => (
                today_with(now, |date| date.first_of_year()),
                end_of_day(&today_with(now, |date| date.last_of_year())),
            ),
        }
    }

    pub fn value(self) -> &'static str {
        match self {
            Self::Today => "today",
            Self::Yesterday => "yesterday",
            Self::ThisWeek => "this_week",
            Self::ThisMonth => "this_month",
            Self::LastMonth => "last_month",
            Self::LastThreeMonths => "last_three_months",
            Self::LastSixMonths => "last_six_months",
            Self::ThisYear => "this_year",
        }
    }
}

/// `Webkul\DataGrid\Exceptions\InvalidColumnException`.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidColumn(pub String);

/// `Webkul\DataGrid\Exceptions\InvalidColumnTypeException`.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidColumnType(pub String);

/// `Webkul\DataGrid\Exceptions\InvalidColumnExpressionException`: a filter value that is neither a
/// string nor an array.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidColumnExpression(pub String);

/// A resolved grid column (`Webkul\DataGrid\Column` as its type class).
#[derive(Clone)]
pub struct Column {
    column_type: ColumnType,
    index: String,
    label: String,
    type_name: String,
    searchable: bool,
    filterable: bool,
    filterable_type: Option<String>,
    filterable_options: Vec<Value>,
    allow_multiple_values: bool,
    sortable: bool,
    exportable: bool,
    visibility: bool,
    local_time: bool,
    closure: Option<RowClosure>,
    column_name: String,
}

impl fmt::Debug for Column {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Column")
            .field("index", &self.index)
            .field("type", &self.type_name)
            .field("column_name", &self.column_name)
            .finish_non_exhaustive()
    }
}

impl Column {
    /// `Column::resolveType($column)`: validate the definition and build the column of its type,
    /// applying the type's own rules. Fails with [`InvalidColumn`] or [`InvalidColumnType`].
    pub fn resolve_type(definition: ColumnDefinition) -> laravel::Result<Self> {
        let attributes = &definition.attributes;

        for key in ["index", "label", "type"] {
            if !attributes.get(key).is_some_and(is_filled) {
                return Err(InvalidColumn(format!(
                    "The `{key}` key is required. Ensure that the `{key}` key is present in all calls to the `addColumn` method."
                ))
                .into());
            }
        }

        let type_name = text(&attributes["type"]);
        let column_type = ColumnType::class_name(&type_name)?;
        let index = text(&attributes["index"]);

        let mut column = Self {
            column_type,
            label: text(&attributes["label"]),
            type_name,
            searchable: flag(attributes, "searchable", false),
            filterable: flag(attributes, "filterable", false),
            filterable_type: None,
            filterable_options: Vec::new(),
            allow_multiple_values: true,
            sortable: flag(attributes, "sortable", false),
            exportable: flag(attributes, "exportable", true),
            visibility: flag(attributes, "visibility", true),
            local_time: flag(attributes, "local_time", false),
            closure: definition.closure.clone(),
            column_name: index.clone(),
            index,
        };

        column.set_filterable_type(
            attributes
                .get("filterable_type")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty()),
        )?;

        let options = match &definition.filterable_options {
            Some(options) => options(),
            None => match attributes.get("filterable_options") {
                Some(Value::Array(options)) => options.clone(),
                _ => Vec::new(),
            },
        };
        column.set_filterable_options(options);
        column.set_allow_multiple_values(flag(attributes, "allow_multiple_values", true));

        Ok(column)
    }

    /// `setFilterableType()`, with the type's own rules.
    fn set_filterable_type(&mut self, filterable_type: Option<&str>) -> laravel::Result<()> {
        let required = match self.column_type {
            ColumnType::Boolean => Some((
                FilterType::Dropdown,
                "Boolean filters will only work with `dropdown` type. Either remove the `filterable_type` or set it to `dropdown`.",
            )),
            ColumnType::Date => Some((
                FilterType::DateRange,
                "Date filters will only work with `date_range` type. Either remove the `filterable_type` or set it to `date_range`.",
            )),
            ColumnType::Datetime => Some((
                FilterType::DatetimeRange,
                "Datetime filters will only work with `datetime_range` type. Either remove the `filterable_type` or set it to `datetime_range`.",
            )),
            _ => None,
        };

        if let (Some((filter, message)), Some(given)) = (required, filterable_type)
            && given != filter.value()
        {
            return Err(InvalidColumn(message.to_owned()).into());
        }

        self.filterable_type = match (self.column_type, filterable_type) {
            (ColumnType::Boolean, None) => Some(FilterType::Dropdown.value().to_owned()),
            (_, given) => given.map(str::to_owned),
        };

        Ok(())
    }

    /// `setFilterableOptions()`, with the type's defaults.
    fn set_filterable_options(&mut self, options: Vec<Value>) {
        self.filterable_options = match self.column_type {
            ColumnType::Boolean if options.is_empty() => vec![
                json!({ "label": trans("admin::app.components.datagrid.filters.boolean-options.true", &[]), "value": 1 }),
                json!({ "label": trans("admin::app.components.datagrid.filters.boolean-options.false", &[]), "value": 0 }),
            ],
            ColumnType::Date | ColumnType::Datetime if options.is_empty() => DateRangeOption::options(),
            _ => options,
        };
    }

    /// `setAllowMultipleValues()`: integer and decimal columns never allow several values.
    fn set_allow_multiple_values(&mut self, allow: bool) {
        self.allow_multiple_values = match self.column_type {
            ColumnType::Integer | ColumnType::Decimal => false,
            _ => allow,
        };
    }

    /// The column type class the column was resolved to.
    pub fn column_type(&self) -> ColumnType {
        self.column_type
    }

    pub fn index(&self) -> &str {
        &self.index
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// `getType()`.
    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    pub fn searchable(&self) -> bool {
        self.searchable
    }

    pub fn filterable(&self) -> bool {
        self.filterable
    }

    pub fn filterable_type(&self) -> Option<&str> {
        self.filterable_type.as_deref()
    }

    pub fn filterable_options(&self) -> &[Value] {
        &self.filterable_options
    }

    pub fn allow_multiple_values(&self) -> bool {
        self.allow_multiple_values
    }

    pub fn sortable(&self) -> bool {
        self.sortable
    }

    pub fn exportable(&self) -> bool {
        self.exportable
    }

    pub fn visibility(&self) -> bool {
        self.visibility
    }

    pub fn closure(&self) -> Option<&RowClosure> {
        self.closure.as_ref()
    }

    /// `getColumnName()`: the query column the index filters and sorts on.
    pub fn column_name(&self) -> &str {
        &self.column_name
    }

    /// `setColumnName($columnName)`: map the index onto another query column (or a raw
    /// expression, such as `COUNT(*)`).
    pub fn set_column_name(&mut self, column_name: impl Into<String>) {
        self.column_name = column_name.into();
    }

    /// `toArray()`.
    pub fn to_array(&self) -> Value {
        json!({
            "index": self.index,
            "label": self.label,
            "type": self.type_name,
            "searchable": self.searchable,
            "filterable": self.filterable,
            "filterable_type": self.filterable_type,
            "filterable_options": self.filterable_options,
            "allow_multiple_values": self.allow_multiple_values,
            "sortable": self.sortable,
            "exportable": self.exportable,
            "visibility": self.visibility,
        })
    }

    /// `likeOperator()`: `ILIKE` on PostgreSQL.
    pub fn like_operator(&self) -> &'static str {
        "ILIKE"
    }

    /// The column (or raw expression) the column name stands for in a query.
    pub fn expression(&self) -> Expr {
        column_expression(&self.column_name)
    }

    /// Whether the column holds moments stored in UTC, which the grid shows on the shop's clock.
    fn is_moment(&self) -> bool {
        matches!(self.column_type, ColumnType::Date | ColumnType::Datetime) && !self.local_time
    }

    /// A stored value as the grid shows and exports it. A bare date names no moment and stays.
    pub(super) fn shown(&self, value: Value) -> Value {
        let moment = value
            .as_str()
            .filter(|_| self.is_moment())
            .and_then(|text| DateTime::strptime(DATE_TIME, text).ok())
            .and_then(|stored| stored.in_tz("UTC").ok()?.in_tz(&php::timezone()).ok());

        moment.map_or(value, |moment| json!(format_date_time(&moment)))
    }

    /// The condition searching the column for a text as the grid shows it.
    pub(super) fn search_condition(&self, value: &str) -> Condition {
        let expression = if self.is_moment() {
            column_expression(&format!(
                "to_char(({}) AT TIME ZONE 'UTC' AT TIME ZONE '{}', 'YYYY-MM-DD HH24:MI:SS')",
                self.column_name,
                php::timezone()
            ))
        } else {
            self.expression()
        };

        expression.like(format!("%{value}%"))
    }

    /// `processFilter($queryBuilder, $requestedValues)`: add the column's filter to the query, as
    /// a nested group of `or` clauses (a `having` group for an aggregate column). Fails with
    /// [`InvalidColumnExpression`] for a value that is neither a string nor an array.
    pub fn process_filter(&self, query: Builder, requested_values: &Value) -> laravel::Result<Builder> {
        let values: Vec<&Value> = match requested_values {
            Value::String(_) => vec![requested_values],
            Value::Array(values) => values.iter().collect(),
            Value::Object(values) => values.values().collect(),
            _ => {
                return Err(InvalidColumnExpression(format!(
                    "Only string and array are allowed for {} column type.",
                    self.column_type.filter_name()
                ))
                .into());
            }
        };

        let dropdown = self.filterable_type.as_deref() == Some(FilterType::Dropdown.value());

        let conditions: Vec<Condition> = match self.column_type {
            ColumnType::Text | ColumnType::Aggregate if dropdown => {
                values.iter().map(|value| self.expression().eq(bind(value))).collect()
            }
            ColumnType::Text | ColumnType::Aggregate => values
                .iter()
                .map(|value| self.expression().like(format!("%{}%", text(value))))
                .collect(),
            ColumnType::Boolean => values.iter().map(|value| self.expression().eq(bind(value))).collect(),
            ColumnType::Integer => values
                .iter()
                .map(|value| self.integer_condition(&text(value)))
                .collect(),
            ColumnType::Decimal => values
                .iter()
                .map(|value| self.decimal_condition(&text(value)))
                .collect(),
            ColumnType::Date | ColumnType::Datetime => return Ok(query.filter(self.date_conditions(requested_values))),
        };

        if self.column_type == ColumnType::Aggregate {
            return Ok(query.having(db::any(conditions)));
        }

        Ok(query.filter(db::any(conditions)))
    }

    /// `applyIntegerFilter()`: `>= 5`, `1 - 5`, or an exact value.
    fn integer_condition(&self, value: &str) -> Condition {
        let value = value.trim();

        if let Some((operator, operand)) = split_operator(value)
            && is_integer(operand)
        {
            return compare(self.expression(), operator, int_value(php_int(operand)));
        }

        if let Some((min, max)) = split_range(value, is_integer) {
            return self
                .expression()
                .between(int_value(php_int(min)), int_value(php_int(max)));
        }

        self.expression().eq(int_value(php_int(value)))
    }

    /// `applyDecimalFilter()`: `> 1.5`, `1.5 - 2.5`, or an exact value.
    fn decimal_condition(&self, value: &str) -> Condition {
        let value = value.trim();

        if let Some((operator, operand)) = split_operator(value)
            && is_decimal(operand)
        {
            return compare(self.expression(), operator, php_float(operand));
        }

        if let Some((min, max)) = split_range(value, is_decimal) {
            return self.expression().between(php_float(min), php_float(max));
        }

        self.expression().eq(php_float(value))
    }

    /// The date column types' `processFilter`: a named range or a single day given as a string,
    /// or ranges given as `[from, to]` pairs, either end of which may be open.
    fn date_conditions(&self, requested_dates: &Value) -> Condition {
        if let Value::String(requested) = requested_dates {
            let range = self
                .filterable_options
                .iter()
                .find(|option| option["name"].as_str() == Some(requested.as_str()));

            let (from, to) = match range {
                Some(option) => (text(&option["from"]), text(&option["to"])),
                None => (requested.clone(), requested.clone()),
            };

            return db::all([self
                .expression()
                .between(self.bound(&from, false), self.bound(&to, true))]);
        }

        let ranges: Vec<&Value> = match requested_dates {
            Value::Array(ranges) => ranges.iter().collect(),
            Value::Object(ranges) => ranges.values().collect(),
            _ => Vec::new(),
        };

        let conditions: Vec<Condition> = ranges
            .into_iter()
            .filter_map(|range| {
                let bound = |index: usize, end: bool| {
                    let value = text(range.get(index).unwrap_or(&Value::Null));
                    (!value.is_empty() && value != "0").then(|| self.bound(&value, end))
                };

                match (bound(0, false), bound(1, true)) {
                    (Some(from), Some(to)) => Some(self.expression().between(from, to)),
                    (Some(from), None) => Some(self.expression().ge(from)),
                    (None, Some(to)) => Some(self.expression().le(to)),
                    (None, None) => None,
                }
            })
            .collect();

        db::all(conditions)
    }

    /// An end of a requested range as the database stores it. A bare day stands for the whole
    /// day, and an hour the clock repeats in autumn is inside the range from its first pass to
    /// its last.
    fn bound(&self, value: &str, end: bool) -> String {
        let value = if value.contains([' ', 'T']) {
            value.to_owned()
        } else {
            format!("{value} {}", if end { "23:59:59" } else { "00:00:00" })
        };
        if !self.is_moment() {
            return value;
        }

        let moment = value
            .parse::<DateTime>()
            .ok()
            .zip(TimeZone::get(&php::timezone()).ok())
            .and_then(|(shown, timezone)| {
                let moment = timezone.to_ambiguous_zoned_datetime(shown);
                if end { moment.later() } else { moment.compatible() }.ok()
            })
            .and_then(|moment| moment.in_tz("UTC").ok());

        moment.map_or(value, |moment| format_date_time(&moment))
    }
}

/// A column name as a query column, or as raw SQL when it is an expression such as `COUNT(*)`
/// (PHP passes `DB::raw()` expressions through as they are).
pub fn column_expression(name: &str) -> Expr {
    let is_column = name
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '*' | '-' | '>' | '[' | ']' | '$'));

    if is_column {
        col(name)
    } else {
        db::expr(db::raw!(AssertSqlSafe(name.to_owned())))
    }
}

fn compare(expression: Expr, operator: &str, value: impl db::IntoExpr) -> Condition {
    match operator {
        ">" => expression.gt(value),
        ">=" => expression.ge(value),
        "<" => expression.lt(value),
        "<=" => expression.le(value),
        _ => expression.eq(value),
    }
}

/// `/^([<>]=?|=)\s*(operand)$/`: the operator and what follows it.
fn split_operator(value: &str) -> Option<(&str, &str)> {
    let operator = ["<=", ">=", "<", ">", "="]
        .into_iter()
        .find(|operator| value.starts_with(operator))?;

    Some((operator, value[operator.len()..].trim_start()))
}

/// `/^(operand)\s*-\s*(operand)$/`.
fn split_range(value: &str, is_operand: fn(&str) -> bool) -> Option<(&str, &str)> {
    let skip = usize::from(value.starts_with('-'));

    value[skip..].char_indices().find_map(|(position, c)| {
        if c != '-' {
            return None;
        }
        let (min, max) = (
            value[..skip + position].trim_end(),
            value[skip + position + 1..].trim_start(),
        );
        (is_operand(min) && is_operand(max) && !min.ends_with(char::is_whitespace)).then_some((min, max))
    })
}

/// `-?\d+`.
fn is_integer(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// `-?[\d.]+`.
fn is_decimal(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.')
}

/// PHP's `(int) $value`: the leading integer of the string, else 0.
fn php_int(value: &str) -> i64 {
    let value = value.trim_start();
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value.strip_prefix('+').unwrap_or(value)),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

    digits.parse::<i64>().map_or(0, |number| sign * number)
}

/// PHP's `(float) $value`: the leading number of the string, else 0.
fn php_float(value: &str) -> f64 {
    let value = value.trim_start();
    let mut end = 0;
    let mut seen_dot = false;
    for (index, c) in value.char_indices() {
        let accepted = c.is_ascii_digit() || (c == '.' && !seen_dot) || (index == 0 && (c == '-' || c == '+'));
        if !accepted {
            break;
        }
        seen_dot |= c == '.';
        end = index + c.len_utf8();
    }

    value[..end].parse().unwrap_or_default()
}

/// An integer bound as the narrowest integer that holds it.
fn int_value(value: i64) -> db::Value<'static> {
    match i32::try_from(value) {
        Ok(value) => value.into(),
        Err(_) => value.into(),
    }
}

/// A requested value bound as PHP binds it: strings as strings, numbers as numbers.
fn bind(value: &Value) -> db::Value<'static> {
    match value {
        Value::Number(number) => match number.as_i64() {
            Some(integer) => int_value(integer),
            None => number.as_f64().unwrap_or_default().into(),
        },
        Value::Bool(flag) => i32::from(*flag).into(),
        Value::Null => Option::<String>::None.into(),
        other => text(other).into(),
    }
}

/// A scalar as PHP casts it to a string.
fn text(value: &Value) -> String {
    crate::support::core::config::display(value)
}

/// PHP's `! empty($value)`.
fn is_filled(value: &Value) -> bool {
    crate::support::core::config::is_truthy(value)
}

/// A boolean attribute, PHP-cast, or its default when missing or `null`.
fn flag(attributes: &Map<String, Value>, key: &str, default: bool) -> bool {
    match attributes.get(key) {
        None | Some(Value::Null) => default,
        Some(value) => crate::support::core::config::is_truthy(value),
    }
}

fn start_of_day(time: &ZonedDateTime) -> ZonedDateTime {
    time.start_of_day().unwrap_or_else(|_| time.clone())
}

fn today_with(
    time: &ZonedDateTime,
    date: impl Fn(laravel::time::civil::Date) -> laravel::time::civil::Date,
) -> ZonedDateTime {
    date(time.date())
        .in_tz(time.time_zone().iana_name().unwrap_or("UTC"))
        .unwrap_or_else(|_| time.clone())
}

fn format_date_time(time: &ZonedDateTime) -> String {
    let civil: DateTime = time.datetime().round(Unit::Second).unwrap_or_else(|_| time.datetime());
    civil.strftime(DATE_TIME).to_string()
}
