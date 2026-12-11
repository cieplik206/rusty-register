//! A grid row decoded column by column as PDO hands it to PHP (`stdClass` of scalars).

use laravel::db::{FromRow, Row as DbRow};
use laravel::numeric::Decimal;
use laravel::time::civil::{Date, DateTime, Time};
use serde_json::{Value, json};

use super::column::Row;

/// A row of any shape: integers and floats as numbers, decimals, dates, times and text as strings.
pub struct GridRow(pub Row);

impl FromRow for GridRow {
    fn from_row(row: &DbRow) -> laravel::Result<Self> {
        let names: Vec<String> = row.column_names().into_iter().map(str::to_owned).collect();

        let mut record = Row::new();
        for (index, name) in names.into_iter().enumerate() {
            record.insert(name, value(row, index)?);
        }

        Ok(Self(record))
    }
}

/// Each driver decodes a column only as the types its database type reads as, so the first type
/// that decodes tells the column's type. PDO's MySQL hands integers and floats over as numbers and
/// decimals as their text; pgsql adds booleans.
fn value(row: &DbRow, index: usize) -> laravel::Result<Value> {
    match row.try_get::<Option<String>>(index) {
        Ok(None) => return Ok(Value::Null),
        Ok(Some(text)) => return Ok(json!(text)),
        Err(_) => {}
    }

    // A decimal with a scale, before the integers its whole values also decode as. MySQL sends
    // the decimal's text, which keeps its trailing zeros.
    if let Ok(decimal) = row.try_get::<Decimal>(index) {
        let text = row.try_get::<Vec<u8>>(index).map_or_else(
            |_| decimal.to_string(),
            |bytes| String::from_utf8_lossy(&bytes).into_owned(),
        );
        if text.contains('.') {
            return Ok(json!(text));
        }
    }

    if let Ok(integer) = row.try_get::<i64>(index) {
        return Ok(json!(integer));
    }
    if let Ok(integer) = row.try_get::<u64>(index) {
        return Ok(json!(integer));
    }
    if let Ok(float) = row.try_get::<f64>(index) {
        return Ok(json!(float));
    }
    if let Ok(flag) = row.try_get::<bool>(index) {
        return Ok(json!(flag));
    }
    if let Ok(time) = row.try_get::<DateTime>(index) {
        return Ok(json!(time.strftime("%Y-%m-%d %H:%M:%S").to_string()));
    }
    if let Ok(date) = row.try_get::<Date>(index) {
        return Ok(json!(date.strftime("%Y-%m-%d").to_string()));
    }
    if let Ok(time) = row.try_get::<Time>(index) {
        return Ok(json!(time.strftime("%H:%M:%S").to_string()));
    }
    if let Ok(value) = row.try_get::<Value>(index) {
        return Ok(json!(value.to_string()));
    }

    // Bytes read as text for a binary column.
    Ok(json!(
        String::from_utf8_lossy(&row.try_get::<Vec<u8>>(index)?).into_owned()
    ))
}
