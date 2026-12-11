//! Ports of `Webkul\DataTransfer\Helpers\Sources\*`: the rows of an import's file (CSV, XML, XLS
//! or XLSX), read one at a time, and the error report written in the file's own format.
//!
//! PHP streams the file from the private disk's path; the port reads it from the disk into memory
//! once, which works on every disk driver.

use std::io::Cursor;

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use laravel::storage;
use serde_json::{Map, Value};

use super::error::ErrorItem;

/// The largest import file read into memory.
const MAX_FILE_SIZE: u64 = 1024 * 1024 * 1024;

/// `AbstractImporter::ERROR_CODE_WRONG_QUOTES`.
pub const ERROR_CODE_WRONG_QUOTES: &str = "wrong_quotes";

/// `AbstractImporter::ERROR_CODE_COLUMNS_NUMBER`.
pub const ERROR_CODE_COLUMNS_NUMBER: &str = "wrong_columns_number";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Xml,
    Xls,
    Xlsx,
}

impl Format {
    /// `Import::getSource()`: the source class the file's extension picks.
    pub fn from_path(path: &str) -> Option<Self> {
        if path.ends_with(".csv") {
            Some(Self::Csv)
        } else if path.ends_with(".xml") {
            Some(Self::Xml)
        } else if path.ends_with(".xls") {
            Some(Self::Xls)
        } else if path.ends_with(".xlsx") {
            Some(Self::Xlsx)
        } else {
            None
        }
    }
}

/// A row of the file as the reader returned it, before it is keyed by the column names.
#[derive(Debug, Clone)]
struct RawRow {
    values: Vec<Value>,
    /// `$foundWrongQuoteFlag` as reading the row left it.
    wrong_quotes: bool,
}

/// `AbstractSource` and its subclasses.
#[derive(Debug, Clone)]
pub struct Source {
    file_path: String,
    format: Format,
    column_names: Vec<Value>,
    total_columns: usize,
    rows: Vec<RawRow>,
    /// The row number `rewind()` lands on: the first data row.
    first_row_number: i64,
    /// The element whose attributes are an XML file's rows.
    element_name: Option<String>,
    position: usize,
    current: Option<RawRow>,
    current_row_number: i64,
}

impl Source {
    /// `new CSV|XML|XLS|XLSX($filePath, $delimiter)`: a file that cannot be opened is a
    /// `LogicException`.
    pub async fn open(file_path: &str, delimiter: &str) -> laravel::Result<Self> {
        let format = Format::from_path(file_path)
            .ok_or_else(|| laravel::Error::msg(format!("Unsupported file type: {file_path}")))?;

        let contents = storage::disk("private")?
            .get_with_limit(file_path, MAX_FILE_SIZE)
            .await
            .map_err(|error| laravel::Error::msg(format!("Unable to open file: '{file_path}': {error}")))?;

        Self::parse(file_path, format, &contents, delimiter)
            .map_err(|error| laravel::Error::msg(format!("Unable to open file: '{file_path}': {error}")))
    }

    fn parse(file_path: &str, format: Format, contents: &[u8], delimiter: &str) -> Result<Self, String> {
        let mut source = Self {
            file_path: file_path.to_owned(),
            format,
            column_names: Vec::new(),
            total_columns: 0,
            rows: Vec::new(),
            first_row_number: 1,
            element_name: None,
            position: 0,
            current: None,
            current_row_number: -1,
        };

        match format {
            Format::Csv => source.parse_csv(contents, delimiter)?,
            Format::Xml => source.parse_xml(contents)?,
            Format::Xls | Format::Xlsx => source.parse_spreadsheet(contents)?,
        }

        Ok(source)
    }

    /// `CSV::initialize()` and `getNextRow()`: `fgetcsv` over every line after the header.
    fn parse_csv(&mut self, contents: &[u8], delimiter: &str) -> Result<(), String> {
        let text = String::from_utf8_lossy(contents);
        let delimiter = delimiter.chars().next().unwrap_or(',');
        let mut reader = CsvReader::new(&text, delimiter);

        let header = reader
            .next_record()
            .ok_or_else(|| format!("The file carries no header row: '{}'", self.file_path))?;

        self.column_names = header;
        self.total_columns = self.column_names.len();

        while let Some(values) = reader.next_record() {
            let wrong_quotes = values.len() != self.total_columns
                && values.iter().any(|value| {
                    value
                        .as_str()
                        .is_some_and(|text| !text.is_empty() && text != "0" && text.contains('\''))
                });

            self.rows.push(RawRow { values, wrong_quotes });
        }

        Ok(())
    }

    /// `XML::initialize()` and `getNextRow()`: every element that has attributes is a row, named
    /// by the attributes of the first one.
    fn parse_xml(&mut self, contents: &[u8]) -> Result<(), String> {
        let text = String::from_utf8_lossy(contents);

        let mut element: Option<(String, Vec<(String, String)>)> = None;
        let mut elements: Vec<(String, Vec<(String, String)>)> = Vec::new();

        for token in xmlparser::Tokenizer::from(text.as_ref()) {
            match token.map_err(|error| error.to_string())? {
                xmlparser::Token::ElementStart { prefix, local, .. } => {
                    element = Some((qualified_name(prefix.as_str(), local.as_str()), Vec::new()));
                }
                xmlparser::Token::Attribute {
                    prefix, local, value, ..
                } => {
                    if let Some((_, attributes)) = element.as_mut() {
                        attributes.push((
                            qualified_name(prefix.as_str(), local.as_str()),
                            unescape_attribute(value.as_str()),
                        ));
                    }
                }
                xmlparser::Token::ElementEnd { end, .. } => {
                    if !matches!(end, xmlparser::ElementEnd::Close(..))
                        && let Some(finished) = element.take()
                        && !finished.1.is_empty()
                    {
                        elements.push(finished);
                    }
                }
                _ => {}
            }
        }

        if let Some((name, attributes)) = elements.first() {
            self.element_name = Some(name.clone());
            self.column_names = attributes.iter().map(|(name, _)| Value::String(name.clone())).collect();
        }

        self.total_columns = self.column_names.len();

        self.rows = elements
            .into_iter()
            .map(|(_, attributes)| RawRow {
                values: attributes.into_iter().map(|(_, value)| Value::String(value)).collect(),
                wrong_quotes: false,
            })
            .collect();

        Ok(())
    }

    /// `XLS|XLSX::initialize()` and `getNextRow()`: the active sheet's first row names the
    /// columns, as far as its last filled cell (`getHighestDataColumn(1)`), and the rows below are
    /// read up to the first one with nothing in those columns.
    fn parse_spreadsheet(&mut self, contents: &[u8]) -> Result<(), String> {
        let mut workbook =
            open_workbook_auto_from_rs(Cursor::new(contents.to_vec())).map_err(|error| error.to_string())?;

        let range = workbook
            .worksheet_range_at(0)
            .ok_or_else(|| "The workbook has no sheet".to_owned())?
            .map_err(|error| error.to_string())?;

        let cell = |row: u32, column: u32| -> Value {
            range
                .get_value((row, column))
                .map(spreadsheet_value)
                .unwrap_or(Value::Null)
        };

        let last_column = match range.end() {
            Some((_, end)) => (0..=end).rev().find(|column| !cell(0, *column).is_null()).unwrap_or(0),
            None => 0,
        };

        self.total_columns = last_column as usize + 1;

        let read_row = |row: u32| -> Option<Vec<Value>> {
            let values: Vec<Value> = (0..=last_column).map(|column| cell(row, column)).collect();

            values.iter().any(php_truthy).then_some(values)
        };

        self.column_names = read_row(0).ok_or_else(|| "The file carries no header row".to_owned())?;
        self.first_row_number = 2;

        let mut row = 1;
        while let Some(values) = read_row(row) {
            self.rows.push(RawRow {
                values,
                wrong_quotes: false,
            });
            row += 1;
        }

        Ok(())
    }

    pub fn format(&self) -> Format {
        self.format
    }

    /// `getColumnNames()`.
    pub fn column_names(&self) -> &[Value] {
        &self.column_names
    }

    /// `getTotalColumns()`.
    pub fn total_columns(&self) -> usize {
        self.total_columns
    }

    /// `getCurrentRowNumber()`.
    pub fn current_row_number(&self) -> i64 {
        self.current_row_number
    }

    /// `valid()`.
    pub fn valid(&self) -> bool {
        self.current_row_number != -1
    }

    /// `rewind()`: back to the first data row.
    pub fn rewind(&mut self) {
        self.position = 0;
        self.current = None;
        self.current_row_number = self.first_row_number - 1;

        self.next();
    }

    /// `next()`.
    pub fn next(&mut self) {
        self.current_row_number += 1;

        match self.rows.get(self.position) {
            Some(row) => {
                self.current = Some(row.clone());
                self.position += 1;
            }
            None => {
                self.current = None;
                self.current_row_number = -1;
            }
        }
    }

    /// `current()`: the row keyed by the column names, or the error code of a row whose columns
    /// do not match the header (`InvalidArgumentException`).
    pub fn current(&self) -> Result<Map<String, Value>, &'static str> {
        let Some(row) = &self.current else {
            return if self.total_columns == 0 {
                Ok(Map::new())
            } else {
                Err(ERROR_CODE_COLUMNS_NUMBER)
            };
        };

        if row.values.len() != self.total_columns {
            return Err(if row.wrong_quotes {
                ERROR_CODE_WRONG_QUOTES
            } else {
                ERROR_CODE_COLUMNS_NUMBER
            });
        }

        Ok(self
            .column_names
            .iter()
            .zip(&row.values)
            .map(|(name, value)| (array_key(name), value.clone()))
            .collect())
    }

    /// `errorFilePath()`: where the error report is first written.
    pub fn error_file_path(&self) -> String {
        format!(
            "imports/{}-error-report.{}",
            laravel::now().timestamp().as_second(),
            self.report_extension()
        )
    }

    /// The extension of the error report. PhpSpreadsheet writes an XLS source's report as BIFF8;
    /// no writer for that format is available here, so it is written as XLSX.
    fn report_extension(&self) -> &str {
        match self.format {
            Format::Csv => "csv",
            Format::Xml => "xml",
            Format::Xls | Format::Xlsx => "xlsx",
        }
    }

    /// `generateErrorReport($errors)`: every readable row of the file with its errors in a last
    /// `errors` column, stored on the private disk. Returns where.
    pub async fn generate_error_report(&mut self, errors: &[(Option<i64>, Vec<ErrorItem>)]) -> laravel::Result<String> {
        self.rewind();

        let mut rows: Vec<Map<String, Value>> = Vec::new();

        while self.valid() {
            let Ok(mut row) = self.current() else {
                self.next();
                continue;
            };

            let messages: Vec<&str> = errors
                .iter()
                .filter(|(row_number, _)| *row_number == Some(self.current_row_number))
                .flat_map(|(_, items)| items)
                .map(|item| item.message.as_str())
                .collect();

            row.insert("errors".to_owned(), Value::String(messages.join("|")));
            rows.push(row);

            self.next();
        }

        let contents = match self.format {
            Format::Csv => self.csv_report(&rows),
            Format::Xml => self.xml_report(&rows),
            Format::Xls | Format::Xlsx => self.spreadsheet_report(&rows)?,
        };

        let path = self.error_file_path();

        storage::disk("private")?.put(&path, contents).await?;

        Ok(path)
    }

    /// The header row of a report: the file's columns and `errors`.
    fn report_header(&self) -> Vec<Value> {
        let mut header = self.column_names.clone();
        header.push(Value::String("errors".to_owned()));
        header
    }

    /// PhpSpreadsheet's CSV writer: every field enclosed, rows ended by `PHP_EOL`.
    fn csv_report(&self, rows: &[Map<String, Value>]) -> Vec<u8> {
        let line = |values: Vec<&Value>| {
            values
                .into_iter()
                .map(|value| format!("\"{}\"", spreadsheet_text(value).replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(",")
        };

        let mut output = String::new();

        output.push_str(&line(self.report_header().iter().collect()));
        output.push('\n');

        for row in rows {
            output.push_str(&line(row.values().collect()));
            output.push('\n');
        }

        output.into_bytes()
    }

    /// `SimpleXMLElement`'s document: a root named for the rows' element in the plural, holding
    /// each row as an element with its values as attributes.
    fn xml_report(&self, rows: &[Map<String, Value>]) -> Vec<u8> {
        let child = self.element_name.clone().unwrap_or_default();
        let parent = plural(&child);

        let mut output = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{parent}>");

        for row in rows {
            output.push('<');
            output.push_str(&child);

            for (key, value) in row {
                output.push_str(&format!(" {key}=\"{}\"", escape_attribute(&spreadsheet_text(value))));
            }

            output.push_str("/>");
        }

        output.push_str(&format!("</{parent}>\n"));

        output.into_bytes()
    }

    fn spreadsheet_report(&self, rows: &[Map<String, Value>]) -> laravel::Result<Vec<u8>> {
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();

        sheet.set_name("Worksheet").map_err(report_error)?;

        let mut write_row = |row: u32, values: Vec<&Value>| -> laravel::Result<()> {
            for (column, value) in values.into_iter().enumerate() {
                let column = u16::try_from(column).map_err(report_error)?;

                match value {
                    Value::Null => {}
                    Value::Bool(flag) => {
                        sheet.write_boolean(row, column, *flag).map_err(report_error)?;
                    }
                    Value::Number(number) => {
                        sheet
                            .write_number(row, column, number.as_f64().unwrap_or_default())
                            .map_err(report_error)?;
                    }
                    other => {
                        sheet
                            .write_string(row, column, spreadsheet_text(other))
                            .map_err(report_error)?;
                    }
                }
            }

            Ok(())
        };

        write_row(0, self.report_header().iter().collect())?;

        for (index, row) in rows.iter().enumerate() {
            write_row(u32::try_from(index + 1).map_err(report_error)?, row.values().collect())?;
        }

        workbook.save_to_buffer().map_err(report_error)
    }
}

fn report_error(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

/// `fgetcsv($handle, 4096, $delimiter)` over a whole file: `"` encloses, `""` is a quote inside an
/// enclosure, `\` escapes the character after it, and a blank line is the one-field row `[null]`.
struct CsvReader<'a> {
    text: &'a str,
    position: usize,
    delimiter: char,
}

impl<'a> CsvReader<'a> {
    fn new(text: &'a str, delimiter: char) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);

        Self {
            text,
            position: 0,
            delimiter,
        }
    }

    fn next_record(&mut self) -> Option<Vec<Value>> {
        let rest = &self.text[self.position..];

        if rest.is_empty() {
            return None;
        }

        let mut chars = rest.char_indices().peekable();
        let mut fields: Vec<Value> = Vec::new();
        let mut field = String::new();
        let mut consumed = rest.len();
        let mut line_has_content = false;

        'record: loop {
            // Leading blanks before an enclosure are dropped.
            let mut leading = String::new();
            while let Some(&(_, character)) = chars.peek() {
                if character == ' ' || character == '\t' {
                    leading.push(character);
                    chars.next();
                } else {
                    break;
                }
            }

            if let Some(&(_, '"')) = chars.peek() {
                chars.next();
                line_has_content = true;

                loop {
                    match chars.next() {
                        None => break,
                        Some((_, '\\')) => {
                            field.push('\\');
                            if let Some((_, escaped)) = chars.next() {
                                field.push(escaped);
                            }
                        }
                        Some((_, '"')) => {
                            if let Some(&(_, '"')) = chars.peek() {
                                chars.next();
                                field.push('"');
                            } else {
                                break;
                            }
                        }
                        Some((_, character)) => field.push(character),
                    }
                }

                // Whatever follows the closing quote, up to the delimiter, belongs to the field.
                loop {
                    match chars.next() {
                        None => {
                            fields.push(Value::String(std::mem::take(&mut field)));
                            break 'record;
                        }
                        Some((index, '\n')) => {
                            fields.push(Value::String(trim_carriage_return(std::mem::take(&mut field))));
                            consumed = index + 1;
                            break 'record;
                        }
                        Some((_, character)) if character == self.delimiter => {
                            fields.push(Value::String(std::mem::take(&mut field)));
                            continue 'record;
                        }
                        Some((_, character)) => field.push(character),
                    }
                }
            }

            field.push_str(&leading);

            loop {
                match chars.next() {
                    None => {
                        line_has_content |= !field.is_empty() || !fields.is_empty();
                        fields.push(Value::String(std::mem::take(&mut field)));
                        break 'record;
                    }
                    Some((index, '\n')) => {
                        let value = trim_carriage_return(std::mem::take(&mut field));
                        line_has_content |= !value.is_empty() || !fields.is_empty();
                        fields.push(Value::String(value));
                        consumed = index + 1;
                        break 'record;
                    }
                    Some((_, character)) if character == self.delimiter => {
                        line_has_content = true;
                        fields.push(Value::String(std::mem::take(&mut field)));
                        continue 'record;
                    }
                    Some((_, character)) => field.push(character),
                }
            }
        }

        self.position += consumed;

        if !line_has_content {
            return Some(vec![Value::Null]);
        }

        Some(fields)
    }
}

fn trim_carriage_return(mut value: String) -> String {
    if value.ends_with('\r') {
        value.pop();
    }

    value
}

fn qualified_name(prefix: &str, local: &str) -> String {
    if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    }
}

/// An attribute's value as `XMLReader` reports it: whitespace normalised to spaces and the
/// character and entity references replaced.
fn unescape_attribute(raw: &str) -> String {
    let normalised = raw.replace(['\t', '\n', '\r'], " ");
    let mut output = String::with_capacity(normalised.len());
    let mut rest = normalised.as_str();

    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        rest = &rest[start..];

        let Some(end) = rest.find(';') else {
            break;
        };

        let entity = &rest[1..end];
        let replacement = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "apos" => Some('\''),
            "quot" => Some('"'),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|decimal| decimal.parse().ok()))
                .and_then(char::from_u32),
        };

        match replacement {
            Some(character) => output.push(character),
            None => output.push_str(&rest[..=end]),
        }

        rest = &rest[end + 1..];
    }

    output.push_str(rest);
    output
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\r', "&#13;")
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
}

/// `Str::pluralStudly($name)` of an element name: its last word in the plural.
fn plural(word: &str) -> String {
    let lower = word.to_lowercase();

    if lower.is_empty() {
        return word.to_owned();
    }

    if let Some(stem) = word.strip_suffix('y')
        && !stem.ends_with(['a', 'e', 'i', 'o', 'u'])
    {
        return format!("{stem}ies");
    }

    if ["s", "x", "z", "ch", "sh"].iter().any(|suffix| lower.ends_with(suffix)) {
        return format!("{word}es");
    }

    format!("{word}s")
}

/// A cell's value as PhpSpreadsheet's `getValue()` returns it.
fn spreadsheet_value(data: &Data) -> Value {
    match data {
        Data::Int(integer) => Value::from(*integer),
        // Office Open XML keeps every number as a double; PhpSpreadsheet reads one written
        // without a fraction (`<v>0</v>`) as an integer, which the `boolean` rule accepts.
        Data::Float(float) if float.fract() == 0.0 && float.abs() < 9.0e15 => Value::from(*float as i64),
        Data::Float(float) => serde_json::Number::from_f64(*float).map_or(Value::Null, Value::Number),
        Data::String(text) | Data::DateTimeIso(text) | Data::DurationIso(text) => Value::String(text.clone()),
        Data::Bool(flag) => Value::Bool(*flag),
        Data::DateTime(date) => serde_json::Number::from_f64(date.as_f64()).map_or(Value::Null, Value::Number),
        Data::Error(error) => Value::String(error.to_string()),
        Data::Empty => Value::Null,
    }
}

/// A value as a report cell shows it.
fn spreadsheet_text(value: &Value) -> String {
    match value {
        Value::Bool(true) => "TRUE".to_owned(),
        Value::Bool(false) => "FALSE".to_owned(),
        other => php_string(other),
    }
}

/// PHP's truthiness, as `array_filter()` keeps values.
pub fn php_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// PHP's `(string) $value` of a scalar.
pub fn php_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) => String::new(),
        Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(integer), _) => integer.to_string(),
            (None, Some(float)) if float.fract() == 0.0 && float.abs() < 1e15 => format!("{float:.0}"),
            (None, Some(float)) => float.to_string(),
            _ => number.to_string(),
        },
        Value::String(text) => text.clone(),
        Value::Array(_) => "Array".to_owned(),
        Value::Object(_) => String::new(),
    }
}

/// The key `array_combine()` files a value under for a column name.
fn array_key(name: &Value) -> String {
    php_string(name)
}
