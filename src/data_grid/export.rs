//! Port of `Webkul\DataGrid\Exports\DataGridExport`: a grid's exportable columns as a spreadsheet.

use laravel::db::Builder;
use serde_json::Value;

use super::column::{Column, Row};
use crate::support::core::sanitizer::sanitize_spreadsheet_value;

/// `DataGridExport`: the grid's query and exportable columns.
#[derive(Clone)]
pub struct DataGridExport {
    pub query: Builder,
    pub columns: Vec<Column>,
}

impl DataGridExport {
    /// `query()`.
    pub fn query(&self) -> Builder {
        self.query.clone()
    }

    /// `headings()`: the labels of the exportable columns.
    pub fn headings(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| column.exportable())
            .map(|column| column.label().to_owned())
            .collect()
    }

    /// `map($record)`: the record's exportable values, each neutralised against formula injection.
    pub fn map(&self, record: &Row) -> Vec<Value> {
        self.columns
            .iter()
            .filter(|column| column.exportable())
            .map(|column| {
                let value = record.get(column.index()).cloned().unwrap_or(Value::Null);
                sanitize_spreadsheet_value(column.shown(value))
            })
            .collect()
    }

    /// The export as CSV: the headings, then each row of the query mapped.
    pub async fn to_csv(&self) -> laravel::Result<String> {
        let rows = self.query.get::<super::GridRow>().await?;

        let mut csv = csv_line(self.headings().into_iter().map(Value::String));
        for row in rows {
            csv.push_str(&csv_line(self.map(&row.0).into_iter()));
        }

        Ok(csv)
    }
}

/// One CSV line, quoting fields as `fputcsv` does.
fn csv_line(fields: impl Iterator<Item = Value>) -> String {
    let fields: Vec<String> = fields
        .map(|field| {
            let text = crate::support::core::config::display(&field);
            if text.contains([',', '"', '\n', '\r', ' ', '\t']) {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text
            }
        })
        .collect();

    format!("{}\n", fields.join(","))
}
