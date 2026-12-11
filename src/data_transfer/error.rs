//! Port of `Webkul\DataTransfer\Helpers\Error`: the errors an import's validation found, by row.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

/// One error of a row (`['code' => ..., 'column' => ..., 'message' => ...]`).
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorItem {
    pub code: String,
    pub column: Option<String>,
    pub message: String,
}

impl ErrorItem {
    pub fn to_json(&self) -> Value {
        json!({ "code": self.code, "column": self.column, "message": self.message })
    }
}

/// A message of `getAllErrorsGroupedByCode()`, with the rows it was found on (`None` for a message
/// of no row).
pub type GroupedMessage = (String, Option<Vec<i64>>);

/// The errors of an import, kept in the order they were found. Errors that belong to no row (the
/// file's columns, a system error) are kept under no row number, as PHP keeps them under `''`.
#[derive(Debug, Default)]
pub struct ErrorHelper {
    items: Vec<(Option<i64>, Vec<ErrorItem>)>,
    invalid_rows: Vec<i64>,
    skipped_rows: Vec<i64>,
    errors_count: usize,
    message_templates: HashMap<String, String>,
}

impl ErrorHelper {
    pub fn new() -> Self {
        Self::default()
    }

    /// `addErrorMessage($code, $template)`.
    pub fn add_error_message(&mut self, code: &str, template: String) {
        self.message_templates.insert(code.to_owned(), template);
    }

    /// `addError($code, $rowNumber, $columnName, $message)`.
    pub fn add_error(&mut self, code: &str, row_number: Option<i64>, column: Option<&str>, message: Option<&str>) {
        if self.is_error_already_added(row_number, code, column) {
            return;
        }

        if let Some(row_number) = row_number
            && !self.invalid_rows.contains(&row_number)
        {
            self.invalid_rows.push(row_number);
        }

        let item = ErrorItem {
            code: code.to_owned(),
            column: column.map(str::to_owned),
            message: self.error_message(code, message, column),
        };

        match self.items.iter_mut().find(|(row, _)| *row == row_number) {
            Some((_, items)) => items.push(item),
            None => self.items.push((row_number, vec![item])),
        }

        self.errors_count += 1;
    }

    /// `isErrorAlreadyAdded($rowNumber, $code, $columnName)`.
    pub fn is_error_already_added(&self, row_number: Option<i64>, code: &str, column: Option<&str>) -> bool {
        self.items
            .iter()
            .filter(|(row, _)| *row == row_number)
            .flat_map(|(_, items)| items)
            .any(|item| item.code == code && item.column.as_deref() == column)
    }

    /// `addRowToSkip($rowNumber)`.
    pub fn add_row_to_skip(&mut self, row_number: Option<i64>) {
        if let Some(row_number) = row_number
            && !self.skipped_rows.contains(&row_number)
        {
            self.skipped_rows.push(row_number);
        }
    }

    /// `isRowInvalid($rowNumber)`.
    pub fn is_row_invalid(&self, row_number: i64) -> bool {
        self.invalid_rows.contains(&row_number) || self.skipped_rows.contains(&row_number)
    }

    /// `getErrorMessage($code, $message, $columnName)`: the given message, else the code's
    /// template, with the column put in its `%s`; the code itself when there is neither.
    fn error_message(&self, code: &str, message: Option<&str>, column: Option<&str>) -> String {
        let mut message = message
            .filter(|message| !php_empty(message))
            .map(str::to_owned)
            .or_else(|| self.message_templates.get(code).cloned())
            .unwrap_or_default();

        if let Some(column) = column
            && !php_empty(column)
            && !php_empty(&message)
        {
            message = sprintf(&message, &[column]);
        }

        if php_empty(&message) {
            message = code.to_owned();
        }

        message
    }

    /// `getInvalidRowsCount()`.
    pub fn invalid_rows_count(&self) -> usize {
        self.invalid_rows.len()
    }

    /// `getErrorsCount()`.
    pub fn errors_count(&self) -> usize {
        self.errors_count
    }

    /// `getAllErrors()`, by row.
    pub fn items(&self) -> &[(Option<i64>, Vec<ErrorItem>)] {
        &self.items
    }

    /// `getAllErrors()` as PHP encodes the array: rows keyed by number, and `""` for the errors
    /// of no row.
    pub fn all_errors(&self) -> Map<String, Value> {
        error_items_to_json(&self.items)
    }

    /// `getAllErrorsGroupedByCode()`: the messages of each code, with the rows each was found on
    /// (`None` for a message of no row).
    pub fn all_errors_grouped_by_code(&self) -> Vec<(String, Vec<GroupedMessage>)> {
        let mut errors: Vec<(String, Vec<GroupedMessage>)> = Vec::new();

        for (row_number, row_errors) in &self.items {
            for error in row_errors {
                let messages = match errors.iter_mut().position(|(code, _)| *code == error.code) {
                    Some(index) => &mut errors[index].1,
                    None => {
                        errors.push((error.code.clone(), Vec::new()));
                        &mut errors.last_mut().expect("just pushed").1
                    }
                };

                let rows = match messages.iter_mut().position(|(message, _)| *message == error.message) {
                    Some(index) => &mut messages[index].1,
                    None => {
                        messages.push((error.message.clone(), None));
                        &mut messages.last_mut().expect("just pushed").1
                    }
                };

                match row_number {
                    None => *rows = None,
                    Some(row_number) => rows.get_or_insert_with(Vec::new).push(*row_number),
                }
            }
        }

        errors
    }
}

/// Error items by row, as PHP's JSON keeps them: `{"1": [...], "": [...]}`.
pub fn error_items_to_json(items: &[(Option<i64>, Vec<ErrorItem>)]) -> Map<String, Value> {
    items
        .iter()
        .map(|(row, errors)| {
            (
                row.map(|row| row.to_string()).unwrap_or_default(),
                Value::Array(errors.iter().map(ErrorItem::to_json).collect()),
            )
        })
        .collect()
}

/// Error items read back from their JSON form; a key that is not a number is the `''` row.
pub fn error_items_from_json(items: &Map<String, Value>) -> Vec<(Option<i64>, Vec<ErrorItem>)> {
    items
        .iter()
        .map(|(row, errors)| {
            let errors = errors
                .as_array()
                .into_iter()
                .flatten()
                .map(|error| ErrorItem {
                    code: text(&error["code"]),
                    column: error["column"].as_str().map(str::to_owned),
                    message: text(&error["message"]),
                })
                .collect();

            (numeric_key(row), errors)
        })
        .collect()
}

/// `is_numeric($rowNumber) ? (int) $rowNumber : null`.
pub fn numeric_key(key: &str) -> Option<i64> {
    let trimmed = key.trim();

    trimmed.parse::<i64>().ok().or_else(|| {
        trimmed
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .map(|number| number as i64)
    })
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// PHP's `empty()` of a string.
fn php_empty(text: &str) -> bool {
    text.is_empty() || text == "0"
}

/// PHP's `sprintf` for the `%s` (and `%1$s`) placeholders the import messages use.
pub fn sprintf(format: &str, arguments: &[&str]) -> String {
    let mut output = String::with_capacity(format.len());
    let mut chars = format.chars().peekable();
    let mut next_argument = 0;

    while let Some(character) = chars.next() {
        if character != '%' {
            output.push(character);
            continue;
        }

        if chars.peek() == Some(&'%') {
            chars.next();
            output.push('%');
            continue;
        }

        let mut spec = String::new();
        while let Some(&next) = chars.peek() {
            spec.push(next);
            chars.next();
            if next.is_ascii_alphabetic() {
                break;
            }
        }

        let index = match spec.split_once('$') {
            Some((position, _)) => position.parse::<usize>().unwrap_or(1).saturating_sub(1),
            None => {
                next_argument += 1;
                next_argument - 1
            }
        };

        output.push_str(arguments.get(index).copied().unwrap_or_default());
    }

    output
}
