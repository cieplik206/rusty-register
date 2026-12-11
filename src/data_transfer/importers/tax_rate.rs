//! Port of `Webkul\DataTransfer\Helpers\Importers\TaxRate\Importer` and its `Storage`.

use std::collections::HashMap;

use laravel::db::{self, Values, col};
use serde_json::{Value, json};

use super::customer::loosely_equal;
use super::{Base, Row, batch_rows, pluck_text, summary, update_batch};
use crate::data_grid::GridRow;
use crate::data_transfer::error::sprintf;
use crate::data_transfer::import::STATE_PROCESSED;
use crate::data_transfer::source::php_string;
use crate::data_transfer::validator::{self, Rule};
use crate::models::data_transfer::ImportBatch;
use crate::support::core::repositories::{RepositoryEntityDeleted, fill};
use crate::support::translator::trans;
use crate::tax::repositories::TAX_RATE_REPOSITORY;

/// The class `config('importers.tax_rates.importer')` names.
pub const CLASS: &str = "Webkul\\DataTransfer\\Helpers\\Importers\\TaxRate\\Importer";

pub const ERROR_IDENTIFIER_NOT_FOUND_FOR_DELETE: &str = "identifier_not_found_to_delete";
pub const ERROR_DUPLICATE_IDENTIFIER: &str = "duplicated_identifier";

/// `$messages`.
pub const MESSAGES: [(&str, &str); 2] = [
    (
        ERROR_IDENTIFIER_NOT_FOUND_FOR_DELETE,
        "data_transfer::app.importers.tax-rates.validation.errors.identifier-not-found",
    ),
    (
        ERROR_DUPLICATE_IDENTIFIER,
        "data_transfer::app.importers.tax-rates.validation.errors.duplicate-identifier",
    ),
];

/// `$validColumnNames`.
pub const VALID_COLUMN_NAMES: [&str; 8] = [
    "identifier",
    "is_zip_range",
    "zip_code",
    "zip_from",
    "zip_to",
    "state",
    "country",
    "tax_rate",
];

/// `fileUniqueColumns()`.
pub const FILE_UNIQUE_COLUMNS: [(&str, &str); 1] = [("identifier", ERROR_DUPLICATE_IDENTIFIER)];

/// The tax rate importer's state: the identifiers the file has used, and the tax rates that exist
/// (`Storage`).
#[derive(Default)]
pub struct TaxRates {
    identifiers: Vec<Value>,
    storage: HashMap<String, i64>,
}

impl TaxRates {
    pub fn new() -> Self {
        Self::default()
    }

    /// `prepareForValidation()`: `Storage::init()`.
    pub async fn prepare_for_validation(&mut self) -> laravel::Result<()> {
        self.storage.clear();

        self.load(&[]).await
    }

    /// `Storage::load($identifiers)`.
    async fn load(&mut self, identifiers: &[String]) -> laravel::Result<()> {
        let mut query = db::table("tax_rates").select([col("id"), col("identifier")]);

        if !identifiers.is_empty() {
            query = query.filter(col("identifier").is_in(identifiers));
        }

        for GridRow(row) in query.get::<GridRow>().await? {
            self.storage.insert(
                php_string(row.get("identifier").unwrap_or(&Value::Null)),
                row.get("id").and_then(Value::as_i64).unwrap_or_default(),
            );
        }

        Ok(())
    }

    /// `isIdentifierExist($identifier)`.
    fn is_identifier_exist(&self, identifier: &Value) -> bool {
        self.storage.contains_key(&php_string(identifier))
    }

    /// `captureValidationState()`.
    pub fn capture_validation_state(&self) -> Value {
        json!({ "identifiers": self.identifiers })
    }

    /// `restoreValidationState($state)`.
    pub fn restore_validation_state(&mut self, state: &Value) {
        self.identifiers = state["identifiers"].as_array().cloned().unwrap_or_default();
    }

    /// `validateRow($rowData, $rowNumber)`.
    pub fn validate_row(&mut self, base: &mut Base, row: &Row, row_number: i64) -> bool {
        if base.already_validated(row_number) {
            return !base.errors.is_row_invalid(row_number);
        }

        let identifier = row.get("identifier").cloned().unwrap_or(Value::Null);

        if base.is_delete() {
            if !self.is_identifier_exist(&identifier) {
                base.skip_row(row_number, ERROR_IDENTIFIER_NOT_FOUND_FOR_DELETE, None, None);

                return false;
            }

            return true;
        }

        let rules = [
            ("identifier", vec![Rule::Required, Rule::String, Rule::Max(255.0)]),
            ("is_zip_range", vec![Rule::Sometimes, Rule::Boolean]),
            (
                "zip_code",
                vec![
                    Rule::Nullable,
                    Rule::RequiredIf("is_zip_range", vec!["0".to_owned()]),
                    Rule::Max(255.0),
                ],
            ),
            (
                "zip_from",
                vec![
                    Rule::Nullable,
                    Rule::RequiredIf("is_zip_range", vec!["1".to_owned()]),
                    Rule::Max(255.0),
                ],
            ),
            (
                "zip_to",
                vec![
                    Rule::Nullable,
                    Rule::RequiredIf("is_zip_range", vec!["1".to_owned()]),
                    Rule::Max(255.0),
                ],
            ),
            ("country", vec![Rule::Required, Rule::String]),
            ("tax_rate", vec![Rule::Required, Rule::Numeric, Rule::Min(0.0001)]),
        ];

        for failure in validator::validate(row, &rules) {
            base.skip_row(
                row_number,
                &failure.code,
                Some(&failure.attribute),
                Some(&failure.message),
            );
        }

        if !self.identifiers.iter().any(|seen| loosely_equal(seen, &identifier)) {
            self.identifiers.push(identifier);
        } else {
            let message = duplicate_value_message(&php_string(&identifier));

            base.skip_row(
                row_number,
                ERROR_DUPLICATE_IDENTIFIER,
                Some("identifier"),
                Some(&message),
            );
        }

        !base.errors.is_row_invalid(row_number)
    }

    /// `importBatch($batch)`.
    pub async fn import_batch(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        if base.is_delete() {
            self.delete_tax_rates(base, batch).await?;
        } else {
            self.save_tax_rates_data(base, batch).await?;
        }

        update_batch(batch, STATE_PROCESSED, Some(summary(base))).await
    }

    /// `deleteTaxRates($batch)`.
    async fn delete_tax_rates(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.load(&pluck_text(&rows, "identifier")).await?;

        let mut ids: Vec<i64> = Vec::new();

        for row in &rows {
            if let Some(id) = self
                .storage
                .get(&php_string(row.get("identifier").unwrap_or(&Value::Null)))
                && !ids.contains(id)
            {
                ids.push(*id);
            }
        }

        base.deleted_items_count = ids.len() as i64;

        db::table("tax_rates").filter(col("id").is_in(&ids)).delete().await?;

        RepositoryEntityDeleted {
            repository: TAX_RATE_REPOSITORY,
            id: 0,
        }
        .dispatch()
        .await?;

        Ok(())
    }

    /// `saveTaxRatesData($batch)`: the rows of identifiers that exist update them (`upsert` by
    /// identifier), the rest are inserted.
    async fn save_tax_rates_data(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.load(&pluck_text(&rows, "identifier")).await?;

        let mut updates: Vec<(String, Row)> = Vec::new();
        let mut inserts: Vec<(String, Row)> = Vec::new();

        for row in rows {
            let identifier = php_string(row.get("identifier").unwrap_or(&Value::Null));
            let list = if self.storage.contains_key(&identifier) {
                &mut updates
            } else {
                &mut inserts
            };

            match list.iter_mut().find(|(existing, _)| *existing == identifier) {
                Some((_, existing)) => *existing = row,
                None => list.push((identifier, row)),
            }
        }

        let values = |row: &Row| {
            row.iter().fold(Values::new(), |values, (column, value)| {
                fill::set(values, column, value)
            })
        };

        if !updates.is_empty() {
            base.updated_items_count += updates.len() as i64;

            for (identifier, row) in &updates {
                db::table("tax_rates")
                    .filter(col("identifier").eq(identifier.as_str()))
                    .update(values(row).set("updated_at", laravel::now()))
                    .await?;
            }
        }

        if !inserts.is_empty() {
            base.created_items_count += inserts.len() as i64;

            let rows: Vec<Values> = inserts
                .iter()
                .map(|(_, row)| {
                    values(row)
                        .set("created_at", laravel::now())
                        .set("updated_at", laravel::now())
                })
                .collect();

            db::table("tax_rates").insert(rows).await?;
        }

        Ok(())
    }
}

/// `prepareRowForDb($rowData)`: `is_zip_range` is stored as `is_zip`.
pub fn prepare_row_for_db(mut row: Row) -> Row {
    let is_zip = row
        .shift_remove("is_zip_range")
        .filter(|value| !value.is_null())
        .unwrap_or(json!(0));

    row.insert("is_zip".to_owned(), is_zip);

    row
}

/// `duplicateValueMessage($column, $value, $context)`.
pub fn duplicate_value_message(value: &str) -> String {
    sprintf(
        &trans(
            "data_transfer::app.importers.tax-rates.validation.errors.duplicate-identifier",
            &[],
        ),
        &[value],
    )
}
