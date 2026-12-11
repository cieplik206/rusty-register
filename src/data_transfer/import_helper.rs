//! Port of `Webkul\DataTransfer\Helpers\Import` bound to an import: validates its file and walks
//! it through processing, linking, indexing and completion.

use laravel::db::{self, Values, col};
use laravel::queue;
use laravel::storage;
use serde_json::{Map, Value, json};

use super::error::{ErrorHelper, numeric_key};
use super::import::{
    ERROR_MESSAGES_PREVIEW, ERROR_ROWS_PREVIEW, STATE_COMPLETED, STATE_DOWNLOADING, STATE_INDEXING, STATE_LINKING,
    STATE_PROCESSING, STATE_VALIDATED, STATE_VALIDATING, has_image_phase, importer, is_indexing_required,
    is_linking_required, is_valid, stats, summary_count,
};
use super::import_repository;
use super::importers::product::images;
use super::importers::{ERROR_CODE_SYSTEM_EXCEPTION, Importer, merge_error_items};
use super::jobs::{CompletedJob, ImportBatchJob, IndexBatchJob, IndexingJob, LinkBatchJob, LinkingJob};
use super::source::{Source, php_truthy};
use crate::models::data_transfer::{Import, ImportBatch};
use crate::support::php;
use crate::support::translator::trans;

/// `app(Import::class)` with its import set.
pub struct ImportHelper {
    import: Import,
    importer: Option<Importer>,
}

impl ImportHelper {
    /// `app(Import::class)->setImport($import)`.
    pub fn new(import: Import) -> Self {
        Self { import, importer: None }
    }

    /// `getImport()`.
    pub fn import(&self) -> &Import {
        &self.import
    }

    /// `setImport($import)`.
    fn set_import(&mut self, import: Import) {
        if let Some(importer) = self.importer.as_mut() {
            importer.set_import(import.clone());
        }

        self.import = import;
    }

    /// `getTypeImporter()`: the importer `config("importers.{$type}.importer")` names, made once.
    pub async fn type_importer(&mut self) -> laravel::Result<&mut Importer> {
        if self.importer.is_none() {
            let class = importer(&self.import.r#type)
                .ok_or_else(|| laravel::Error::msg(format!("No importer for the type: {}", self.import.r#type)))?;

            self.importer = Some(Importer::make(&class, self.import.clone()).await?);
        }

        Ok(self.importer.as_mut().expect("made above"))
    }

    /// `getSource()`: the source for the import's file, by its extension.
    pub async fn source(&self) -> laravel::Result<Source> {
        Source::open(&self.import.file_path, &self.import.field_separator).await
    }

    /// The importer, with a fresh source of the import's file (`setSource($this->getSource())`).
    async fn importer_with_source(&mut self) -> laravel::Result<&mut Importer> {
        let source = self.source().await?;
        let importer = self.type_importer().await?;

        importer.set_source(source);

        Ok(importer)
    }

    /// `validate()`: the whole file at once. A failure is reported and kept as a system error.
    pub async fn validate(&mut self) -> laravel::Result<bool> {
        let validated = async {
            let importer = self.importer_with_source().await?;

            importer.validate_data().await
        }
        .await;

        if let Err(error) = validated {
            laravel::report(error);

            self.type_importer().await?.base.errors.add_error(
                ERROR_CODE_SYSTEM_EXCEPTION,
                None,
                None,
                Some(&trans("data_transfer::app.validation.errors.system", &[])),
            );
        }

        let processed_rows_count = self.type_importer().await?.processed_rows_count();

        self.save_validation(processed_rows_count).await?;

        Ok(self.is_valid())
    }

    /// The import validated, with its counts, errors and error report.
    async fn save_validation(&mut self, processed_rows_count: i64) -> laravel::Result<()> {
        let (invalid_rows_count, errors_count) = {
            let errors = &self.type_importer().await?.base.errors;

            (errors.invalid_rows_count(), errors.errors_count())
        };

        let formatted_errors = self.formatted_errors().await?;
        let error_file_path = self.upload_error_report().await?;

        let import = import_repository::update(
            &json!({
                "state": STATE_VALIDATED,
                "processed_rows_count": processed_rows_count,
                "invalid_rows_count": invalid_rows_count,
                "errors_count": errors_count,
                "errors": formatted_errors,
                "error_file_path": error_file_path,
            }),
            self.import.id,
        )
        .await?;

        self.set_import(import);

        Ok(())
    }

    /// `validateChunk($limit)`: the next chunk of a validation the browser drives, or the whole
    /// file at once for an importer that cannot validate in chunks.
    pub async fn validate_chunk(&mut self, limit: Option<usize>) -> laravel::Result<Value> {
        if !self.importer_with_source().await?.supports_chunked_validation() {
            return self.validate_whole_file().await;
        }

        let mut state = self.read_validation_state().await?;

        if !state.contains_key("total") {
            let total = self.type_importer().await?.source_row_count()?;
            state.insert("total".to_owned(), json!(total));
        }

        let total = state.get("total").and_then(Value::as_i64).unwrap_or_default();

        let importer = self.type_importer().await?;
        let limit = limit.unwrap_or_else(|| importer.validation_chunk_size());

        let mut state = match importer.validate_chunk_rows(state.clone(), limit).await {
            Ok(state) => state,
            Err(error) => {
                laravel::report(error);

                importer.base.errors.add_error(
                    ERROR_CODE_SYSTEM_EXCEPTION,
                    None,
                    None,
                    Some(&trans("data_transfer::app.validation.errors.system", &[])),
                );

                let accumulated = state
                    .get("error_items")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();

                state.insert("done".to_owned(), json!(true));
                state.insert(
                    "error_items".to_owned(),
                    Value::Object(merge_error_items(accumulated, importer.base.errors.all_errors())),
                );

                state
            }
        };

        let done = state.get("done").is_some_and(php_truthy);

        if done {
            self.finalize_chunked_validation(&mut state).await?;
            self.clear_validation_state().await?;
        } else {
            self.write_validation_state(&state).await?;
        }

        let offset = state.get("offset").and_then(Value::as_i64).unwrap_or_default();
        let invalid = state
            .get("error_items")
            .and_then(Value::as_object)
            .map(|items| {
                items
                    .keys()
                    .filter(|row_number| numeric_key(row_number).is_some())
                    .count()
            })
            .unwrap_or_default();

        Ok(json!({
            "processed": offset.min(total),
            "total": total,
            "invalid": invalid,
            "done": done,
            "is_valid": if done { self.is_valid() } else { true },
            "import": if done { json!(self.import) } else { Value::Null },
        }))
    }

    /// `queueValidation()`: the file's validation handed to queued jobs. Returns how many rows
    /// they validate.
    pub async fn queue_validation(&mut self) -> laravel::Result<usize> {
        if !self.importer_with_source().await?.supports_chunked_validation() {
            self.validate().await?;

            return Ok(0);
        }

        let import = import_repository::update(&json!({ "state": STATE_VALIDATING }), self.import.id).await?;
        self.set_import(import);

        let total = self.type_importer().await?.queue_validation().await?;

        if total == 0 {
            self.finalize_queued_validation().await?;
        }

        Ok(total)
    }

    /// `queuedValidationProgress()`.
    pub async fn queued_validation_progress(&mut self) -> laravel::Result<Value> {
        let importer = self.type_importer().await?;

        if !importer.supports_chunked_validation() {
            return Ok(no_images_progress());
        }

        importer.queued_validation_progress().await
    }

    /// `finalizeQueuedValidation()`: what the queued chunks found, merged and saved.
    pub async fn finalize_queued_validation(&mut self) -> laravel::Result<()> {
        if !self.importer_with_source().await?.supports_chunked_validation() {
            self.validate().await?;

            return Ok(());
        }

        let importer = self.type_importer().await?;

        importer.set_error_helper(ErrorHelper::new());

        let (processed, error_items) = importer.merge_validation_fragments().await?;

        importer.finalize_chunked_errors(&error_items);

        self.save_validation(processed).await
    }

    /// `finalizeChunkedValidation($state)`.
    async fn finalize_chunked_validation(&mut self, state: &mut Map<String, Value>) -> laravel::Result<()> {
        let importer = self.importer_with_source().await?;

        importer.set_error_helper(ErrorHelper::new());

        let error_items = state
            .get("error_items")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        importer.finalize_chunked_errors(&error_items);

        let offset = state.get("offset").and_then(Value::as_i64).unwrap_or_default();

        self.save_validation(offset).await
    }

    /// `validateWholeFile()`.
    async fn validate_whole_file(&mut self) -> laravel::Result<Value> {
        self.validate().await?;

        let total = i64::from(self.import.processed_rows_count);

        Ok(json!({
            "processed": total,
            "total": total,
            "invalid": self.import.invalid_rows_count,
            "done": true,
            "is_valid": self.is_valid(),
            "import": self.import,
        }))
    }

    /// `hasImagePhase()`.
    pub fn has_image_phase(&self) -> bool {
        has_image_phase(&self.import)
    }

    /// `downloadImages()`: the next images of the file fetched, for an import whose images are
    /// links.
    pub async fn download_images(&mut self) -> laravel::Result<Value> {
        if !self.has_image_phase() {
            return Ok(no_images_progress());
        }

        images::download_images_batch(&self.import).await
    }

    /// `queueImageDownload()`.
    pub async fn queue_image_download(&mut self) -> laravel::Result<i64> {
        if !self.has_image_phase() {
            return Ok(0);
        }

        // Flagged before the batch goes out: on a synchronous queue its jobs run inside the
        // dispatch, so a state written afterwards would land on top of what they left.
        let import = import_repository::update(&json!({ "state": STATE_DOWNLOADING }), self.import.id).await?;

        self.set_import(import);

        let total = images::queue_image_download(&self.import).await?;

        // Links mode with nothing to fetch dispatches nothing that would move the import on.
        if total == 0 {
            let import = import_repository::update(&json!({ "state": STATE_VALIDATED }), self.import.id).await?;

            self.set_import(import);
        }

        Ok(total)
    }

    /// `queuedImageProgress()`.
    pub async fn queued_image_progress(&mut self) -> laravel::Result<Value> {
        if !self.has_image_phase() {
            return Ok(no_images_progress());
        }

        images::queued_image_progress(&self.import).await
    }

    /// `isValid()`.
    pub fn is_valid(&self) -> bool {
        is_valid(&self.import)
    }

    /// `isLinkingRequired()`.
    pub fn is_linking_required(&self) -> bool {
        is_linking_required(&self.import)
    }

    /// `isIndexingRequired()`.
    pub fn is_indexing_required(&self) -> bool {
        is_indexing_required(&self.import)
    }

    /// `start($importBatch)`: one batch imported in a transaction, or, with no batch, every batch
    /// queued with the steps after it.
    pub async fn start(&mut self, batch: Option<&ImportBatch>) -> laravel::Result<()> {
        let import = self.import.clone();
        let importer = self.type_importer().await?;

        db::transaction(async |_| match batch {
            Some(batch) => importer.import_batch(batch).await,
            None => import_data(&import).await,
        })
        .await
    }

    /// `link($importBatch)`.
    pub async fn link(&mut self, batch: &ImportBatch) -> laravel::Result<()> {
        let importer = self.type_importer().await?;

        db::transaction(async |_| importer.link_batch(batch).await).await
    }

    /// `index($importBatch)`.
    pub async fn index(&mut self, batch: &ImportBatch) -> laravel::Result<()> {
        let importer = self.type_importer().await?;

        db::transaction(async |_| importer.index_batch(batch).await).await
    }

    /// `started()`.
    pub async fn started(&mut self) -> laravel::Result<()> {
        let import =
            import_repository::update(&json!({ "state": STATE_PROCESSING, "summary": [] }), self.import.id).await?;

        self.set_import(import);
        self.touch("started_at").await
    }

    /// `claimForProcessing()`: the import moved on to processing, unless another request already
    /// did (`ImportRepository::transitionState()`).
    pub async fn claim_for_processing(&mut self) -> laravel::Result<bool> {
        let claimed = db::table("imports")
            .filter(col("id").eq(self.import.id))
            .filter(col("state").is_in(vec![STATE_VALIDATED, STATE_DOWNLOADING]))
            .update(
                Values::new()
                    .set("started_at", laravel::now())
                    .set("summary", "[]")
                    .set("state", STATE_PROCESSING),
            )
            .await?;

        if claimed == 0 {
            return Ok(false);
        }

        self.set_import(Import::find_or_fail(self.import.id).await?);

        Ok(true)
    }

    /// `linking()`.
    pub async fn linking(&mut self) -> laravel::Result<()> {
        let import = import_repository::update(&json!({ "state": STATE_LINKING }), self.import.id).await?;

        self.set_import(import);

        Ok(())
    }

    /// `indexing()`.
    pub async fn indexing(&mut self) -> laravel::Result<()> {
        let import = import_repository::update(&json!({ "state": STATE_INDEXING }), self.import.id).await?;

        self.set_import(import);

        Ok(())
    }

    /// `completed()`: what every batch did, summed up on the import.
    pub async fn completed(&mut self) -> laravel::Result<()> {
        let batches = ImportBatch::query()
            .filter(ImportBatch::import_id.eq(self.import.id))
            .get()
            .await?;

        if batches.is_empty() {
            return Err(laravel::Error::msg("The import has no batches to sum up"));
        }

        let import = import_repository::update(
            &json!({ "state": STATE_COMPLETED, "summary": batch_summary(&batches) }),
            self.import.id,
        )
        .await?;

        self.set_import(import);
        self.touch("completed_at").await
    }

    /// `stats($state)`.
    pub async fn stats(&self, state: &str) -> laravel::Result<Value> {
        stats(&self.import, state).await
    }

    /// `now()` saved in one of the import's timestamp columns.
    async fn touch(&mut self, column: &str) -> laravel::Result<()> {
        db::table("imports")
            .filter(col("id").eq(self.import.id))
            .update(Values::new().set(column, laravel::now()))
            .await?;

        let import = Import::find_or_fail(self.import.id).await?;
        self.set_import(import);

        Ok(())
    }

    /// `getFormattedErrors()`: each message with the rows it was found on, up to
    /// `ERROR_MESSAGES_PREVIEW` messages.
    async fn formatted_errors(&mut self) -> laravel::Result<Vec<String>> {
        let grouped = self.type_importer().await?.base.errors.all_errors_grouped_by_code();

        let mut errors = Vec::new();
        let mut hidden_messages = 0;

        for (_, messages) in grouped {
            for (message, row_numbers) in messages {
                if errors.len() >= ERROR_MESSAGES_PREVIEW {
                    hidden_messages += 1;
                    continue;
                }

                errors.push(match row_numbers {
                    Some(row_numbers) if !row_numbers.is_empty() => {
                        format!("{}: {message}", summarize_row_numbers(&row_numbers))
                    }
                    _ => message,
                });
            }
        }

        if hidden_messages > 0 {
            errors.push(trans(
                "data_transfer::app.validation.errors.more-issues",
                &[("count", &php::number_format(f64::from(hidden_messages), 0, ".", ","))],
            ));
        }

        Ok(errors)
    }

    /// `uploadErrorReport()`: the file's rows with their errors, when any row has one.
    async fn upload_error_report(&mut self) -> laravel::Result<Option<String>> {
        let importer = self.type_importer().await?;

        if importer.base.errors.errors_count() == 0 || importer.base.errors.invalid_rows_count() == 0 {
            return Ok(None);
        }

        let errors = importer.base.errors.items().to_vec();
        let path = importer.source_mut()?.generate_error_report(&errors).await?;

        self.relocate_error_report(&path).await
    }

    /// `relocateErrorReport($path)`: the report moved under the import's own folder.
    async fn relocate_error_report(&self, path: &str) -> laravel::Result<Option<String>> {
        let disk = storage::disk("private")?;

        if !disk.exists(path).await? {
            return Ok(None);
        }

        let destination = format!("imports/{}/processed/{}", self.import.id, self.error_report_name(path));

        disk.delete(&destination).await?;

        if disk.move_to(path, &destination).await.is_ok() {
            return Ok(Some(destination));
        }

        if disk.copy(path, &destination).await.is_ok() {
            disk.delete(path).await?;

            return Ok(Some(destination));
        }

        Ok(disk.exists(path).await?.then(|| path.to_owned()))
    }

    /// `errorReportName($generatedPath)`: named after the import's file.
    fn error_report_name(&self, generated_path: &str) -> String {
        let source = php::basename(&self.import.file_path);

        let (stem, source_extension) = split_extension(&source);
        let base = if stem.is_empty() { "import" } else { stem };

        let (_, generated_extension) = split_extension(generated_path);
        let extension = [generated_extension, source_extension]
            .into_iter()
            .find(|extension| !extension.is_empty())
            .unwrap_or("csv");

        format!("{base}-validation-errors.{extension}")
    }

    fn validation_state_path(&self) -> String {
        format!("imports/{}/processed/validation-state.json", self.import.id)
    }

    /// `readValidationState()`.
    async fn read_validation_state(&self) -> laravel::Result<Map<String, Value>> {
        let disk = storage::disk("private")?;
        let path = self.validation_state_path();

        if !disk.exists(&path).await? {
            return Ok(Map::new());
        }

        let contents = disk.get(&path).await?;

        Ok(serde_json::from_slice::<Value>(&contents)
            .ok()
            .and_then(|state| state.as_object().cloned())
            .unwrap_or_default())
    }

    /// `writeValidationState($state)`.
    async fn write_validation_state(&self, state: &Map<String, Value>) -> laravel::Result<()> {
        storage::disk("private")?
            .put(&self.validation_state_path(), Value::Object(state.clone()).to_string())
            .await
    }

    /// `clearValidationState()`.
    async fn clear_validation_state(&self) -> laravel::Result<()> {
        storage::disk("private")?.delete(&self.validation_state_path()).await
    }
}

/// `AbstractImporter::importData()` without a batch: every batch imported by a queued job, then
/// linking, indexing and completion chained after them.
async fn import_data(import: &Import) -> laravel::Result<()> {
    let batches = ImportBatch::query()
        .filter(ImportBatch::import_id.eq(import.id))
        .get()
        .await?;

    let import_jobs: Vec<ImportBatchJob> = batches
        .iter()
        .map(|batch| ImportBatchJob {
            import_batch: batch.clone(),
        })
        .collect();

    let mut chain = queue::chain(queue::batch(import_jobs).allow_failures());

    if is_linking_required(import) && !batches.is_empty() {
        let link_jobs: Vec<LinkBatchJob> = batches
            .iter()
            .map(|batch| LinkBatchJob {
                import_batch: batch.clone(),
            })
            .collect();

        chain = chain
            .then(LinkingJob { import: import.clone() })
            .then(queue::batch(link_jobs).allow_failures());
    }

    if is_indexing_required(import) && !batches.is_empty() {
        let index_jobs: Vec<IndexBatchJob> = batches
            .iter()
            .map(|batch| IndexBatchJob {
                import_batch: batch.clone(),
            })
            .collect();

        chain = chain
            .then(IndexingJob { import: import.clone() })
            .then(queue::batch(index_jobs).allow_failures());
    }

    chain.then(CompletedJob { import: import.clone() }).await?;

    Ok(())
}

/// `noImagesProgress()`: a single, already finished step.
fn no_images_progress() -> Value {
    json!({ "total": 0, "processed": 0, "progress": 100, "done": true })
}

/// `summarizeRowNumbers($rowNumbers)`: the first `ERROR_ROWS_PREVIEW` rows, then how many more.
fn summarize_row_numbers(row_numbers: &[i64]) -> String {
    let shown: Vec<String> = row_numbers
        .iter()
        .take(ERROR_ROWS_PREVIEW)
        .map(ToString::to_string)
        .collect();

    let mut summary = format!("Row(s) {}", shown.join(", "));
    let remaining = row_numbers.len() - shown.len();

    if remaining > 0 {
        summary.push(' ');
        summary.push_str(&trans(
            "data_transfer::app.validation.errors.more-rows",
            &[("count", &php::number_format(remaining as f64, 0, ".", ","))],
        ));
    }

    summary
}

/// `pathinfo($path, PATHINFO_FILENAME)` and `PATHINFO_EXTENSION`.
fn split_extension(path: &str) -> (&str, &str) {
    let name = path.rsplit('/').next().unwrap_or(path);

    match name.rsplit_once('.') {
        Some((stem, extension)) => (stem, extension),
        None => (name, ""),
    }
}

/// `SUM(..)` of the batches' summaries, as PDO reads the sums: numeric strings.
fn batch_summary(batches: &[ImportBatch]) -> Value {
    let sum = |key: &str| {
        batches
            .iter()
            .map(|batch| summary_count(batch.summary.as_ref(), key))
            .sum::<i64>()
            .to_string()
    };

    json!({ "created": sum("created"), "updated": sum("updated"), "deleted": sum("deleted") })
}
