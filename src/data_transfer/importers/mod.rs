//! Ports of `Webkul\DataTransfer\Helpers\Importers\AbstractImporter` and its
//! `Concerns\ValidatesInChunks`, with the importers of each type.

pub mod customer;
pub mod product;
pub mod tax_rate;

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::db::{self, Values, col};
use laravel::queue;
use laravel::storage;
use laravel::stream::TryStreamExt;
use serde_json::{Map, Value, json};

use super::error::{ErrorHelper, error_items_from_json, error_items_to_json, numeric_key};
use super::import::{ACTION_DELETE, STATE_VALIDATING};
use super::jobs::{FinalizeQueuedValidation, ValidateChunk};
use super::source::Source;
use crate::models::data_transfer::{Import, ImportBatch};
use crate::support::core::repositories::fill;
use crate::support::translator::trans;

pub const ERROR_CODE_SYSTEM_EXCEPTION: &str = "system_exception";
pub const ERROR_CODE_COLUMN_NOT_FOUND: &str = "column_not_found";
pub const ERROR_CODE_COLUMN_EMPTY_HEADER: &str = "column_empty_header";
pub const ERROR_CODE_COLUMN_NAME_INVALID: &str = "column_name_invalid";
pub const ERROR_CODE_INVALID_ATTRIBUTE: &str = "invalid_attribute_name";
pub const ERROR_CODE_WRONG_QUOTES: &str = super::source::ERROR_CODE_WRONG_QUOTES;
pub const ERROR_CODE_COLUMNS_NUMBER: &str = super::source::ERROR_CODE_COLUMNS_NUMBER;

/// `$errorMessages`.
const ERROR_MESSAGES: [(&str, &str); 7] = [
    (
        ERROR_CODE_SYSTEM_EXCEPTION,
        "data_transfer::app.validation.errors.system",
    ),
    (
        ERROR_CODE_COLUMN_NOT_FOUND,
        "data_transfer::app.validation.errors.column-not-found",
    ),
    (
        ERROR_CODE_COLUMN_EMPTY_HEADER,
        "data_transfer::app.validation.errors.column-empty-headers",
    ),
    (
        ERROR_CODE_COLUMN_NAME_INVALID,
        "data_transfer::app.validation.errors.column-name-invalid",
    ),
    (
        ERROR_CODE_INVALID_ATTRIBUTE,
        "data_transfer::app.validation.errors.invalid-attribute",
    ),
    (
        ERROR_CODE_WRONG_QUOTES,
        "data_transfer::app.validation.errors.wrong-quotes",
    ),
    (
        ERROR_CODE_COLUMNS_NUMBER,
        "data_transfer::app.validation.errors.column-numbers",
    ),
];

/// `AbstractImporter::BATCH_SIZE`: the rows each import batch holds.
pub const BATCH_SIZE: usize = 100;

/// `$validationChunkSize`.
pub const VALIDATION_CHUNK_SIZE: usize = 500;

/// A row of the file, keyed by column.
pub type Row = Map<String, Value>;

/// What every importer keeps while it validates and imports: the import, its errors and counts.
pub struct Base {
    pub import: Import,
    pub errors: ErrorHelper,
    /// `$validatedRows`.
    pub validated_rows: HashSet<i64>,
    pub processed_rows_count: i64,
    pub created_items_count: i64,
    pub updated_items_count: i64,
    pub deleted_items_count: i64,
}

impl Base {
    /// `skipRow($rowNumber, $errorCode, $columnName, $errorMessage)`.
    pub fn skip_row(&mut self, row_number: i64, code: &str, column: Option<&str>, message: Option<&str>) {
        self.errors.add_error(code, Some(row_number), column, message);
        self.errors.add_row_to_skip(Some(row_number));
    }

    /// `isset($this->validatedRows[$rowNumber])`, marking the row as validated.
    pub fn already_validated(&mut self, row_number: i64) -> bool {
        !self.validated_rows.insert(row_number)
    }

    pub fn is_delete(&self) -> bool {
        self.import.action == ACTION_DELETE
    }
}

/// The importer of an import's type.
pub enum Kind {
    Customer(customer::Customers),
    TaxRate(tax_rate::TaxRates),
    Product(Box<product::Products>),
}

/// `AbstractImporter`: an importer of a type, with the source it reads.
pub struct Importer {
    pub base: Base,
    source: Option<Source>,
    kind: Kind,
}

impl Importer {
    /// `app()->make($importerConfig['importer'])->setImport($import)->setErrorHelper(..)`.
    pub async fn make(class: &str, import: Import) -> laravel::Result<Self> {
        let kind = match class {
            customer::CLASS => Kind::Customer(customer::Customers::new().await?),
            tax_rate::CLASS => Kind::TaxRate(tax_rate::TaxRates::new()),
            product::CLASS => Kind::Product(Box::new(product::Products::new().await?)),
            other => return Err(laravel::Error::msg(format!("Unknown importer: {other}"))),
        };

        let mut importer = Self {
            base: Base {
                import,
                errors: ErrorHelper::new(),
                validated_rows: HashSet::new(),
                processed_rows_count: 0,
                created_items_count: 0,
                updated_items_count: 0,
                deleted_items_count: 0,
            },
            source: None,
            kind,
        };

        importer.set_error_helper(ErrorHelper::new());

        Ok(importer)
    }

    /// `setErrorHelper($errorHelper)`, with `initErrorMessages()`: the type's messages first, then
    /// the shared ones.
    pub fn set_error_helper(&mut self, mut errors: ErrorHelper) {
        let messages: &[(&str, &str)] = match &self.kind {
            Kind::Customer(_) => &customer::MESSAGES,
            Kind::TaxRate(_) => &tax_rate::MESSAGES,
            Kind::Product(_) => &product::MESSAGES,
        };

        for (code, key) in messages.iter().chain(ERROR_MESSAGES.iter()) {
            errors.add_error_message(code, trans(key, &[]));
        }

        self.base.errors = errors;
    }

    pub fn set_import(&mut self, import: Import) {
        self.base.import = import;
    }

    /// `setSource($source)`.
    pub fn set_source(&mut self, source: Source) {
        self.source = Some(source);
    }

    /// `getSource()`.
    pub fn source_mut(&mut self) -> laravel::Result<&mut Source> {
        self.source
            .as_mut()
            .ok_or_else(|| laravel::Error::msg("The importer has no source"))
    }

    fn source(&self) -> laravel::Result<&Source> {
        self.source
            .as_ref()
            .ok_or_else(|| laravel::Error::msg("The importer has no source"))
    }

    pub fn kind_mut(&mut self) -> &mut Kind {
        &mut self.kind
    }

    /// `$validColumnNames`.
    fn valid_column_names(&self) -> Vec<String> {
        match &self.kind {
            Kind::Customer(_) => customer::VALID_COLUMN_NAMES
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            Kind::TaxRate(_) => tax_rate::VALID_COLUMN_NAMES
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            Kind::Product(products) => products.valid_column_names(),
        }
    }

    /// `$permanentAttributes`.
    fn permanent_attributes(&self) -> &'static [&'static str] {
        match &self.kind {
            Kind::Customer(_) => &["email"],
            Kind::TaxRate(_) => &["identifier"],
            Kind::Product(_) => &["sku"],
        }
    }

    /// `supportsChunkedValidation()`.
    pub fn supports_chunked_validation(&self) -> bool {
        match &self.kind {
            Kind::Customer(_) | Kind::TaxRate(_) => true,
            Kind::Product(_) => product::CHUNKED_VALIDATION_SUPPORTED,
        }
    }

    /// `getValidationChunkSize()`.
    pub fn validation_chunk_size(&self) -> usize {
        VALIDATION_CHUNK_SIZE
    }

    /// `isLinkingRequired()`.
    pub fn is_linking_required(&self) -> bool {
        !self.base.is_delete() && matches!(self.kind, Kind::Product(_))
    }

    /// `isIndexingRequired()`.
    pub fn is_indexing_required(&self) -> bool {
        self.is_linking_required()
    }

    /// `getProcessedRowsCount()`.
    pub fn processed_rows_count(&self) -> i64 {
        self.base.processed_rows_count
    }

    /// `resetItemCounts()`.
    pub fn reset_item_counts(&mut self) {
        self.base.created_items_count = 0;
        self.base.updated_items_count = 0;
        self.base.deleted_items_count = 0;
    }

    /// `releaseBatchMemory()`.
    pub fn release_batch_memory(&mut self) {
        self.base.validated_rows.clear();

        if let Kind::Product(products) = &mut self.kind {
            products.release_batch_memory();
        }
    }

    /// `prepareForValidation()`.
    async fn prepare_for_validation(&mut self) -> laravel::Result<()> {
        match &mut self.kind {
            Kind::Customer(customers) => customers.prepare_for_validation().await,
            Kind::TaxRate(tax_rates) => tax_rates.prepare_for_validation().await,
            Kind::Product(products) => products.prepare_for_validation(&self.base).await,
        }
    }

    /// `validateRow($rowData, $rowNumber)`.
    pub async fn validate_row(&mut self, row: &Row, row_number: i64) -> laravel::Result<bool> {
        match &mut self.kind {
            Kind::Customer(customers) => Ok(customers.validate_row(&mut self.base, row, row_number)),
            Kind::TaxRate(tax_rates) => Ok(tax_rates.validate_row(&mut self.base, row, row_number)),
            Kind::Product(products) => products.validate_row(&mut self.base, row, row_number).await,
        }
    }

    /// `prepareRowForDb($rowData)`: blank values stored as `null`.
    fn prepare_row_for_db(&self, row: &Row) -> Row {
        let row: Row = row
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    Value::String(text) if text.is_empty() => Value::Null,
                    other => other.clone(),
                };

                (key.clone(), value)
            })
            .collect();

        match &self.kind {
            Kind::TaxRate(_) => tax_rate::prepare_row_for_db(row),
            Kind::Product(products) => products.prepare_row_for_db(row),
            Kind::Customer(_) => row,
        }
    }

    /// `importBatch($batch)`.
    pub async fn import_batch(&mut self, batch: &ImportBatch) -> laravel::Result<()> {
        match &mut self.kind {
            Kind::Customer(customers) => customers.import_batch(&mut self.base, batch).await,
            Kind::TaxRate(tax_rates) => tax_rates.import_batch(&mut self.base, batch).await,
            Kind::Product(products) => products.import_batch(&mut self.base, batch).await,
        }
    }

    /// `linkBatch($batch)`, which only the product importer has.
    pub async fn link_batch(&mut self, batch: &ImportBatch) -> laravel::Result<()> {
        match &mut self.kind {
            Kind::Product(products) => products.link_batch(&mut self.base, batch).await,
            _ => Err(laravel::Error::msg("The importer does not link batches")),
        }
    }

    /// `indexBatch($batch)`, which only the product importer has.
    pub async fn index_batch(&mut self, batch: &ImportBatch) -> laravel::Result<()> {
        match &mut self.kind {
            Kind::Product(products) => products.index_batch(&mut self.base, batch).await,
            _ => Err(laravel::Error::msg("The importer does not index batches")),
        }
    }

    /// `captureValidationState()`.
    fn capture_validation_state(&self) -> Value {
        match &self.kind {
            Kind::Customer(customers) => customers.capture_validation_state(),
            Kind::TaxRate(tax_rates) => tax_rates.capture_validation_state(),
            Kind::Product(products) => products.capture_validation_state(),
        }
    }

    /// `restoreValidationState($state)`.
    fn restore_validation_state(&mut self, state: &Value) {
        match &mut self.kind {
            Kind::Customer(customers) => customers.restore_validation_state(state),
            Kind::TaxRate(tax_rates) => tax_rates.restore_validation_state(state),
            Kind::Product(products) => products.restore_validation_state(state),
        }
    }

    /// `afterChunkValidated()`.
    async fn after_chunk_validated(&mut self) -> laravel::Result<()> {
        match &mut self.kind {
            Kind::Product(products) => products.after_chunk_validated(&mut self.base).await,
            _ => Ok(()),
        }
    }

    /// `fileUniqueColumns()`: the columns no two rows of a file may share, with the error code.
    fn file_unique_columns(&self) -> &'static [(&'static str, &'static str)] {
        match &self.kind {
            Kind::Customer(_) => &customer::FILE_UNIQUE_COLUMNS,
            Kind::TaxRate(_) => &tax_rate::FILE_UNIQUE_COLUMNS,
            Kind::Product(_) => &product::FILE_UNIQUE_COLUMNS,
        }
    }

    /// `uniqueRowContext($rowData)`.
    fn unique_row_context(&self, row: &Row) -> Value {
        match &self.kind {
            Kind::Product(products) => products.unique_row_context(row),
            _ => json!([]),
        }
    }

    /// `duplicateValueMessage($column, $value, $context)`.
    fn duplicate_value_message(&self, column: &str, value: &str, context: &Value) -> Option<String> {
        match &self.kind {
            Kind::Customer(_) => Some(customer::duplicate_value_message(column, value)),
            Kind::TaxRate(_) => Some(tax_rate::duplicate_value_message(value)),
            Kind::Product(products) => products.duplicate_value_message(column, value, context),
        }
    }

    /// `validateData()`: the file's columns, then each row into batches when they are right.
    pub async fn validate_data(&mut self) -> laravel::Result<()> {
        self.prepare_for_validation().await?;

        self.validate_columns()?;

        if self.base.errors.errors_count() == 0 {
            self.save_validated_batches().await?;
        }

        Ok(())
    }

    /// `validateColumns()`: the required columns are there, and every column has a valid name the
    /// importer knows.
    pub fn validate_columns(&mut self) -> laravel::Result<()> {
        static NAME: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"^[a-z][a-z0-9_]*$").expect("valid pattern"));

        let column_names: Vec<Value> = self.source()?.column_names().to_vec();
        let names: Vec<String> = column_names.iter().map(super::source::php_string).collect();
        let valid_names = self.valid_column_names();

        let mut errors: Vec<(&str, Vec<String>)> = Vec::new();
        let mut add =
            |code: &'static str, value: String| match errors.iter_mut().find(|(existing, _)| *existing == code) {
                Some((_, values)) => values.push(value),
                None => errors.push((code, vec![value])),
            };

        let absent: Vec<&str> = self
            .permanent_attributes()
            .iter()
            .copied()
            .filter(|attribute| !names.iter().any(|name| name == attribute))
            .collect();

        for attribute in absent {
            add(ERROR_CODE_COLUMN_NOT_FOUND, attribute.to_owned());
        }

        for (number, (value, name)) in column_names.iter().zip(&names).enumerate() {
            if !super::source::php_truthy(value) {
                add(ERROR_CODE_COLUMN_EMPTY_HEADER, (number + 1).to_string());
            } else if !(value.is_string() && NAME.is_match(name)) {
                add(ERROR_CODE_COLUMN_NAME_INVALID, name.clone());
            } else if !valid_names.contains(name) {
                add(ERROR_CODE_INVALID_ATTRIBUTE, name.clone());
            }
        }

        for (code, values) in errors {
            self.base
                .errors
                .add_error(code, None, Some(&values.join("\", \"")), None);
        }

        Ok(())
    }

    /// `saveValidatedBatches()`: the valid rows, `BATCH_SIZE` to a batch, in place of the
    /// import's earlier batches.
    async fn save_validated_batches(&mut self) -> laravel::Result<()> {
        if matches!(self.kind, Kind::Product(_)) {
            self.validate_every_row().await?;

            if let Kind::Product(products) = &mut self.kind {
                products.check_for_duplicate_url_keys(&mut self.base).await?;
            }
        }

        let import_id = self.base.import.id;

        delete_batches(import_id).await?;

        self.source_mut()?.rewind();

        let mut batch_rows: Vec<Value> = Vec::new();

        loop {
            let valid = self.source()?.valid();

            if !valid && batch_rows.is_empty() {
                break;
            }

            if batch_rows.len() == BATCH_SIZE || !valid {
                create_batch(import_id, std::mem::take(&mut batch_rows)).await?;
            }

            if valid {
                let source = self.source()?;
                let row_number = source.current_row_number();
                let row = source.current().map_err(laravel::Error::msg)?;

                if self.validate_row(&row, row_number).await? {
                    batch_rows.push(Value::Object(self.prepare_row_for_db(&row)));
                }

                self.base.processed_rows_count += 1;
                self.source_mut()?.next();
            }
        }

        Ok(())
    }

    /// The product importer's `saveValidatedBatches()` first validates every row it can read, so
    /// the URL keys of the whole file are known before any row is batched.
    async fn validate_every_row(&mut self) -> laravel::Result<()> {
        self.source_mut()?.rewind();

        while self.source()?.valid() {
            let source = self.source()?;

            if let Ok(row) = source.current() {
                let row_number = source.current_row_number();

                self.validate_row(&row, row_number).await?;
            }

            self.source_mut()?.next();
        }

        Ok(())
    }

    /// `validateChunkRows($state, $limit)`: the next `limit` rows of a validation the browser
    /// drives a chunk at a time, carrying what it needs between requests in `state`.
    pub async fn validate_chunk_rows(
        &mut self,
        state: Map<String, Value>,
        limit: usize,
    ) -> laravel::Result<Map<String, Value>> {
        let mut state = state;
        let accumulated = state
            .get("error_items")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        if !state.get("header_done").is_some_and(super::source::php_truthy) {
            self.validate_columns()?;

            if self.base.errors.errors_count() > 0 {
                state.insert("offset".to_owned(), json!(0));
                state.insert("header_done".to_owned(), json!(true));
                state.insert("done".to_owned(), json!(true));
                state.insert(
                    "error_items".to_owned(),
                    Value::Object(merge_error_items(accumulated, self.base.errors.all_errors())),
                );

                return Ok(state);
            }

            delete_batches(self.base.import.id).await?;
        }

        self.prepare_for_validation().await?;
        self.restore_validation_state(state.get("global").unwrap_or(&json!({})));

        let mut offset = state.get("offset").and_then(Value::as_u64).unwrap_or_default() as usize;
        let mut batch_carry: Vec<Value> = state
            .get("batch_carry")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        self.seek_source(offset)?;

        let mut chunk_rows: Vec<(i64, Row)> = Vec::new();
        let mut processed = 0;

        while self.source()?.valid() && processed < limit {
            let source = self.source()?;
            let Ok(row) = source.current() else {
                self.source_mut()?.next();
                continue;
            };
            let row_number = source.current_row_number();

            self.validate_row(&row, row_number).await?;

            chunk_rows.push((row_number, row));
            processed += 1;
            offset += 1;

            self.source_mut()?.next();
        }

        self.after_chunk_validated().await?;

        let done = !self.source()?.valid();

        self.build_batches(&chunk_rows, &mut batch_carry, done).await?;

        state.insert("offset".to_owned(), json!(offset));
        state.insert("global".to_owned(), self.capture_validation_state());
        state.insert("batch_carry".to_owned(), Value::Array(batch_carry));
        state.insert(
            "error_items".to_owned(),
            Value::Object(merge_error_items(accumulated, self.base.errors.all_errors())),
        );
        state.insert("header_done".to_owned(), json!(true));
        state.insert("done".to_owned(), json!(done));

        Ok(state)
    }

    /// `queueValidation()`: the file's rows validated by queued jobs of `validationChunkSize`
    /// rows, merged when the last one finishes. Returns how many rows the file has.
    pub async fn queue_validation(&mut self) -> laravel::Result<usize> {
        self.validate_columns()?;

        let column_errors = self.base.errors.all_errors();
        let total = self.source_row_count()?;

        storage::disk("private")?
            .delete_directory(&self.validation_fragment_dir())
            .await?;

        self.write_validation_queue_state(&json!({ "total": total, "column_errors": column_errors }))
            .await?;

        if !column_errors.is_empty() || total == 0 {
            return Ok(0);
        }

        delete_batches(self.base.import.id).await?;

        let import_id = self.base.import.id;
        let chunk_size = VALIDATION_CHUNK_SIZE;
        let jobs: Vec<ValidateChunk> = (0..total)
            .step_by(chunk_size)
            .enumerate()
            .map(|(index, offset)| ValidateChunk {
                import_id,
                offset,
                limit: chunk_size,
                chunk_index: index,
            })
            .collect();

        queue::batch(jobs)
            .name(format!("import-validate-{import_id}"))
            .allow_failures()
            .finally(FinalizeQueuedValidation { import_id })
            .await?;

        Ok(total)
    }

    /// `validateChunkFragment($offset, $limit)`: one queued job's rows, validated on their own,
    /// with what the merge needs to find the rows that repeat a value of an earlier chunk.
    pub async fn validate_chunk_fragment(&mut self, offset: usize, limit: usize) -> laravel::Result<Value> {
        self.prepare_for_validation().await?;
        self.restore_validation_state(&json!([]));
        self.base.validated_rows.clear();

        self.seek_source(offset)?;

        let unique_columns = self.file_unique_columns();
        let mut chunk_rows: Vec<(i64, Row)> = Vec::new();
        let mut unique_values = Map::new();
        let mut processed = 0;

        while self.source()?.valid() && processed < limit {
            let source = self.source()?;
            let Ok(row) = source.current() else {
                self.source_mut()?.next();
                continue;
            };
            let row_number = source.current_row_number();

            self.validate_row(&row, row_number).await?;

            for (column, _) in unique_columns {
                if let Some(value) = row.get(*column)
                    && !value.is_null()
                    && value.as_str() != Some("")
                {
                    let entry = json!({
                        "value": value,
                        "row_number": row_number,
                        "context": self.unique_row_context(&row),
                    });

                    match unique_values.get_mut(*column).and_then(Value::as_array_mut) {
                        Some(entries) => entries.push(entry),
                        None => {
                            unique_values.insert((*column).to_owned(), json!([entry]));
                        }
                    }
                }
            }

            chunk_rows.push((row_number, row));
            processed += 1;

            self.source_mut()?.next();
        }

        self.after_chunk_validated().await?;

        let valid_rows: Vec<Value> = chunk_rows
            .iter()
            .filter(|(row_number, _)| !self.base.errors.is_row_invalid(*row_number))
            .map(|(row_number, row)| json!({ "row_number": row_number, "data": self.prepare_row_for_db(row) }))
            .collect();

        Ok(json!({
            "offset": offset,
            "processed": processed,
            "valid_rows": valid_rows,
            "error_items": self.base.errors.all_errors(),
            "unique_values": unique_values,
        }))
    }

    /// `hasValidationFragment($chunkIndex)`.
    pub async fn has_validation_fragment(&self, chunk_index: usize) -> laravel::Result<bool> {
        storage::disk("private")?
            .exists(&format!("{}/{chunk_index}.json", self.validation_fragment_dir()))
            .await
    }

    /// `writeValidationFragment($chunkIndex, $fragment)`.
    pub async fn write_validation_fragment(&self, chunk_index: usize, fragment: &Value) -> laravel::Result<()> {
        storage::disk("private")?
            .put(
                &format!("{}/{chunk_index}.json", self.validation_fragment_dir()),
                fragment.to_string(),
            )
            .await
    }

    /// The fragments the queued jobs wrote.
    async fn validation_fragments(&self) -> laravel::Result<Vec<Value>> {
        let disk = storage::disk("private")?;

        let files: Vec<String> = disk
            .files(&self.validation_fragment_dir())
            .try_collect()
            .await
            .unwrap_or_default();

        let mut fragments = Vec::new();

        for file in files {
            let contents = disk.get(&file).await?;
            let fragment: Value = serde_json::from_slice(&contents).unwrap_or_else(|_| json!({}));

            fragments.push(if fragment.is_object() { fragment } else { json!({}) });
        }

        Ok(fragments)
    }

    /// `mergeValidationFragments()`: the queued jobs' rows put together in file order, the rows
    /// that repeat an earlier row's unique value failed, and the valid rows saved in batches.
    pub async fn merge_validation_fragments(&mut self) -> laravel::Result<(i64, Map<String, Value>)> {
        let mut fragments = self.validation_fragments().await?;

        fragments.sort_by_key(|fragment| fragment["offset"].as_u64().unwrap_or_default());

        let mut error_items = self
            .read_validation_queue_state()
            .await?
            .get("column_errors")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        let mut invalid_rows: HashSet<i64> = error_items
            .keys()
            .filter_map(|row_number| numeric_key(row_number))
            .collect();

        let mut processed = 0;

        for fragment in &fragments {
            processed += fragment["processed"].as_i64().unwrap_or_default();

            for (row_number, row_errors) in fragment["error_items"].as_object().into_iter().flatten() {
                error_items.insert(row_number.clone(), row_errors.clone());

                if let Some(row_number) = numeric_key(row_number) {
                    invalid_rows.insert(row_number);
                }
            }
        }

        self.merge_unique_columns(&fragments, &mut error_items, &mut invalid_rows);

        let import_id = self.base.import.id;
        let mut batch_carry: Vec<Value> = Vec::new();

        for fragment in &fragments {
            for valid_row in fragment["valid_rows"].as_array().into_iter().flatten() {
                if valid_row["row_number"]
                    .as_i64()
                    .is_some_and(|row_number| invalid_rows.contains(&row_number))
                {
                    continue;
                }

                batch_carry.push(valid_row["data"].clone());

                if batch_carry.len() >= BATCH_SIZE {
                    let rows: Vec<Value> = batch_carry.drain(..BATCH_SIZE).collect();
                    create_batch(import_id, rows).await?;
                }
            }
        }

        if !batch_carry.is_empty() {
            create_batch(import_id, batch_carry).await?;
        }

        Ok((processed, error_items))
    }

    /// `queuedValidationProgress()`.
    pub async fn queued_validation_progress(&self) -> laravel::Result<Value> {
        let total = self
            .read_validation_queue_state()
            .await?
            .get("total")
            .and_then(Value::as_i64)
            .unwrap_or_default();

        if self.base.import.state != STATE_VALIDATING {
            return Ok(json!({ "total": total, "processed": total, "progress": 100, "done": true }));
        }

        let processed: i64 = self
            .validation_fragments()
            .await?
            .iter()
            .map(|fragment| fragment["processed"].as_i64().unwrap_or_default())
            .sum();

        let processed = if total > 0 { processed.min(total) } else { 0 };
        let progress = if total > 0 {
            (processed as f64 / total as f64 * 100.0).floor() as i64
        } else {
            100
        };

        Ok(json!({ "total": total, "processed": processed, "progress": progress, "done": false }))
    }

    /// `finalizeChunkedErrors($errorItems)`: the errors the chunks found, put back into the error
    /// helper. Returns the invalid rows and errors counts.
    pub fn finalize_chunked_errors(&mut self, error_items: &Map<String, Value>) -> (usize, usize) {
        for (row_number, row_errors) in error_items_from_json(error_items) {
            for error in row_errors {
                self.base
                    .errors
                    .add_error(&error.code, row_number, None, Some(&error.message));

                if row_number.is_some() {
                    self.base.errors.add_row_to_skip(row_number);
                }
            }
        }

        (self.base.errors.invalid_rows_count(), self.base.errors.errors_count())
    }

    /// `mergeUniqueColumns($fragments, $errorItems, $invalidRows)`: a value that an earlier row of
    /// the file already had fails the later row.
    fn merge_unique_columns(
        &self,
        fragments: &[Value],
        error_items: &mut Map<String, Value>,
        invalid_rows: &mut HashSet<i64>,
    ) {
        let unique_columns = self.file_unique_columns();

        if unique_columns.is_empty() {
            return;
        }

        let mut seen: Vec<(String, String, Value)> = Vec::new();

        for fragment in fragments {
            for (column, code) in unique_columns {
                for entry in fragment["unique_values"][*column].as_array().into_iter().flatten() {
                    let value = super::source::php_string(&entry["value"]);
                    let row_number = entry["row_number"].as_i64().unwrap_or_default();

                    let Some((_, _, context)) = seen
                        .iter()
                        .find(|(seen_column, seen_value, _)| seen_column == column && *seen_value == value)
                    else {
                        seen.push(((*column).to_owned(), value, entry["context"].clone()));
                        continue;
                    };

                    if invalid_rows.contains(&row_number) {
                        continue;
                    }

                    let error = json!({
                        "code": code,
                        "column": column,
                        "message": self.duplicate_value_message(column, &value, context),
                    });

                    match error_items
                        .get_mut(&row_number.to_string())
                        .and_then(Value::as_array_mut)
                    {
                        Some(errors) => errors.push(error),
                        None => {
                            error_items.insert(row_number.to_string(), json!([error]));
                        }
                    }

                    invalid_rows.insert(row_number);
                }
            }
        }
    }

    /// `buildBatches($chunkRows, $batchCarry, $flush)`: the chunk's valid rows added to the rows
    /// waiting for a batch, saving every full batch, and the rest at the end of the file.
    async fn build_batches(
        &self,
        chunk_rows: &[(i64, Row)],
        batch_carry: &mut Vec<Value>,
        flush: bool,
    ) -> laravel::Result<()> {
        let import_id = self.base.import.id;

        for (row_number, row) in chunk_rows {
            if self.base.errors.is_row_invalid(*row_number) {
                continue;
            }

            batch_carry.push(Value::Object(self.prepare_row_for_db(row)));

            if batch_carry.len() >= BATCH_SIZE {
                let rows: Vec<Value> = batch_carry.drain(..BATCH_SIZE).collect();
                create_batch(import_id, rows).await?;
            }
        }

        if flush && !batch_carry.is_empty() {
            create_batch(import_id, std::mem::take(batch_carry)).await?;
        }

        Ok(())
    }

    /// `seekSource($source, $offset)`.
    fn seek_source(&mut self, offset: usize) -> laravel::Result<()> {
        let source = self.source_mut()?;

        source.rewind();

        for _ in 0..offset {
            if !source.valid() {
                break;
            }

            source.next();
        }

        Ok(())
    }

    /// `sourceRowCount()`.
    pub fn source_row_count(&mut self) -> laravel::Result<usize> {
        let source = self.source_mut()?;

        source.rewind();

        let mut count = 0;
        while source.valid() {
            count += 1;
            source.next();
        }

        Ok(count)
    }

    fn validation_fragment_dir(&self) -> String {
        format!("imports/{}/processed/validation-fragments", self.base.import.id)
    }

    fn validation_queue_state_path(&self) -> String {
        format!("imports/{}/processed/validation-queue.json", self.base.import.id)
    }

    async fn read_validation_queue_state(&self) -> laravel::Result<Map<String, Value>> {
        let disk = storage::disk("private")?;
        let path = self.validation_queue_state_path();

        if !disk.exists(&path).await? {
            return Ok(Map::new());
        }

        let contents = disk.get(&path).await?;

        Ok(serde_json::from_slice::<Value>(&contents)
            .ok()
            .and_then(|state| state.as_object().cloned())
            .unwrap_or_default())
    }

    async fn write_validation_queue_state(&self, state: &Value) -> laravel::Result<()> {
        storage::disk("private")?
            .put(&self.validation_queue_state_path(), state.to_string())
            .await
    }
}

/// `mergeErrorItems($accumulated, $chunkErrors)`: `array_replace`.
pub fn merge_error_items(mut accumulated: Map<String, Value>, chunk_errors: Map<String, Value>) -> Map<String, Value> {
    for (row_number, errors) in chunk_errors {
        accumulated.insert(row_number, errors);
    }

    accumulated
}

/// `ImportBatchRepository::create(['import_id' => .., 'data' => ..])`.
pub async fn create_batch(import_id: u32, rows: Vec<Value>) -> laravel::Result<()> {
    db::table("import_batches")
        .insert(vec![
            fill::set(Values::new(), "data", &Value::Array(rows)).set("import_id", import_id),
        ])
        .await?;

    Ok(())
}

/// `ImportBatchRepository::deleteWhere(['import_id' => ..])`.
pub async fn delete_batches(import_id: u32) -> laravel::Result<()> {
    db::table("import_batches")
        .filter(col("import_id").eq(import_id))
        .delete()
        .await?;

    Ok(())
}

/// `ImportBatchRepository::update(['state' => .., 'summary' => ..], $id)`.
pub async fn update_batch(batch: &ImportBatch, state: &str, summary: Option<Value>) -> laravel::Result<()> {
    let mut values = Values::new().set("state", state);

    if let Some(summary) = summary {
        values = fill::set(values, "summary", &summary);
    }

    db::table("import_batches")
        .filter(col("id").eq(batch.id))
        .update(values)
        .await?;

    Ok(())
}

/// The batch's summary of what an importer did.
pub fn summary(base: &Base) -> Value {
    json!({
        "created": base.created_items_count,
        "updated": base.updated_items_count,
        "deleted": base.deleted_items_count,
    })
}

/// The rows a batch holds.
pub fn batch_rows(batch: &ImportBatch) -> Vec<Row> {
    batch
        .data
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row.as_object().cloned())
        .collect()
}

/// `Arr::pluck($batch->data, $key)` as text.
pub fn pluck_text(rows: &[Row], key: &str) -> Vec<String> {
    rows.iter()
        .map(|row| super::source::php_string(row.get(key).unwrap_or(&Value::Null)))
        .collect()
}

/// The error items of `errors`, as JSON.
pub fn errors_json(errors: &ErrorHelper) -> Map<String, Value> {
    error_items_to_json(errors.items())
}
