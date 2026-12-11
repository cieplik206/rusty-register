//! Ports of `Webkul\DataTransfer\Jobs\Import\*`: the queued steps of an import.

use laravel::queue::{self, Attempt, Queueable, callback, job};
use laravel::task;
use laravel::time::ToSpan;

use super::import::ImportHelper;
use super::importers::Importer;
use super::importers::product::images;
use crate::models::data_transfer::{Import, ImportBatch};

/// `ImportBatch`: writes one batch of an import.
#[derive(Queueable)]
pub struct ImportBatchJob {
    pub import_batch: ImportBatch,
}

#[job(name = "data_transfer.import.import_batch")]
impl ImportBatchJob {
    async fn handle(self) -> laravel::Result<()> {
        let mut helper = ImportHelper::new(Import::find_or_fail(self.import_batch.import_id).await?);
        let importer = helper.type_importer().await?;

        let result = retry_on_deadlock(importer, &self.import_batch, Step::Import).await;

        importer.release_batch_memory();

        result
    }
}

/// `LinkBatch`: links one batch's products to the products they name.
#[derive(Queueable)]
pub struct LinkBatchJob {
    pub import_batch: ImportBatch,
}

#[job(name = "data_transfer.import.link_batch")]
impl LinkBatchJob {
    async fn handle(self) -> laravel::Result<()> {
        let mut helper = ImportHelper::new(Import::find_or_fail(self.import_batch.import_id).await?);
        let importer = helper.type_importer().await?;

        let result = retry_on_deadlock(importer, &self.import_batch, Step::Link).await;

        importer.release_batch_memory();

        result
    }
}

/// `IndexBatch`: indexes one batch's products.
#[derive(Queueable)]
pub struct IndexBatchJob {
    pub import_batch: ImportBatch,
}

#[job(name = "data_transfer.import.index_batch")]
impl IndexBatchJob {
    async fn handle(self) -> laravel::Result<()> {
        let mut helper = ImportHelper::new(Import::find_or_fail(self.import_batch.import_id).await?);
        let importer = helper.type_importer().await?;

        let result = retry_on_deadlock(importer, &self.import_batch, Step::Index).await;

        importer.release_batch_memory();

        result
    }
}

/// `Linking`: moves the import on to linking.
#[derive(Queueable)]
pub struct LinkingJob {
    pub import: Import,
}

#[job(name = "data_transfer.import.linking")]
impl LinkingJob {
    async fn handle(self) -> laravel::Result<()> {
        ImportHelper::new(self.import).linking().await
    }
}

/// `Indexing`: moves the import on to indexing.
#[derive(Queueable)]
pub struct IndexingJob {
    pub import: Import,
}

#[job(name = "data_transfer.import.indexing")]
impl IndexingJob {
    async fn handle(self) -> laravel::Result<()> {
        ImportHelper::new(self.import).indexing().await
    }
}

/// `Completed`: sums up the batches and completes the import.
#[derive(Queueable)]
pub struct CompletedJob {
    pub import: Import,
}

#[job(name = "data_transfer.import.completed")]
impl CompletedJob {
    async fn handle(self) -> laravel::Result<()> {
        ImportHelper::new(self.import).completed().await
    }
}

/// `ValidateChunk`: validates one chunk of a queued validation into its fragment file.
#[derive(Queueable)]
pub struct ValidateChunk {
    pub import_id: u32,
    pub offset: usize,
    pub limit: usize,
    pub chunk_index: usize,
}

#[job(name = "data_transfer.import.validate_chunk", tries = 1)]
impl ValidateChunk {
    async fn handle(self) -> laravel::Result<()> {
        let Some(import) = Import::find(self.import_id).await? else {
            return Ok(());
        };

        let mut helper = ImportHelper::new(import);
        let source = helper.source().await?;
        let importer = helper.type_importer().await?;

        importer.set_source(source);

        if !importer.supports_chunked_validation() || importer.has_validation_fragment(self.chunk_index).await? {
            return Ok(());
        }

        let fragment = importer.validate_chunk_fragment(self.offset, self.limit).await?;

        importer.write_validation_fragment(self.chunk_index, &fragment).await
    }
}

/// The `finally` of a queued validation's batch: merges what the chunks found.
#[derive(Queueable)]
pub struct FinalizeQueuedValidation {
    pub import_id: u32,
}

#[callback]
impl FinalizeQueuedValidation {
    async fn finally(self) -> laravel::Result<()> {
        let Some(import) = Import::find(self.import_id).await? else {
            return Ok(());
        };

        ImportHelper::new(import).finalize_queued_validation().await
    }
}

/// `DownloadImages`: one chunk of a queued image download fetched into its fragment file.
#[derive(Queueable)]
pub struct DownloadImages {
    pub import_id: u32,
    pub urls: Vec<String>,
    pub chunk_index: usize,
}

#[job(name = "data_transfer.import.download_images", tries = 1)]
impl DownloadImages {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        if let Some(batch_id) = attempt.batch_id()
            && queue::find_batch(batch_id)
                .await?
                .is_some_and(|batch| batch.is_cancelled())
        {
            return Ok(());
        }

        let Some(import) = Import::find(self.import_id).await? else {
            return Ok(());
        };

        // `method_exists($importer, 'downloadImageUrls')`: only the product importer fetches images.
        if !super::import::type_supports_images(Some(&import.r#type)) {
            return Ok(());
        }

        if images::has_image_fragment(&import, self.chunk_index).await? {
            return Ok(());
        }

        let fragment = images::download_image_urls(&import, &self.urls).await;

        images::write_image_fragment(&import, self.chunk_index, &fragment).await
    }
}

/// The `finally` of a queued image download's batch: merges what the jobs fetched.
#[derive(Queueable)]
pub struct MergeImageFragments {
    pub import_id: u32,
}

#[callback]
impl MergeImageFragments {
    async fn finally(self) -> laravel::Result<()> {
        let Some(import) = Import::find(self.import_id).await? else {
            return Ok(());
        };

        images::merge_image_fragments(&import).await
    }
}

/// The batch step a batch job runs.
#[derive(Clone, Copy)]
enum Step {
    Import,
    Link,
    Index,
}

/// `RetriesOnDeadlock::retryOnDeadlock()`: the step run again, up to five times, while the
/// database aborts it for a deadlock or lock wait.
async fn retry_on_deadlock(importer: &mut Importer, batch: &ImportBatch, step: Step) -> laravel::Result<()> {
    const ATTEMPTS: i64 = 5;

    for attempt in 1.. {
        let result = match step {
            Step::Import => {
                importer.reset_item_counts();
                importer.import_batch(batch).await
            }
            Step::Link => importer.link_batch(batch).await,
            Step::Index => importer.index_batch(batch).await,
        };

        match result {
            Err(error) if attempt < ATTEMPTS && caused_by_concurrency_error(&error) => {
                task::sleep((attempt * 100).milliseconds()).await;
            }
            result => return result,
        }
    }

    Ok(())
}

/// `DetectsConcurrencyErrors::causedByConcurrencyError()`.
fn caused_by_concurrency_error(error: &laravel::Error) -> bool {
    let message = error.to_string();

    [
        "Deadlock found when trying to get lock",
        "deadlock detected",
        "The database file is locked",
        "database is locked",
        "database table is locked",
        "A table in the database is locked",
        "has been chosen as the deadlock victim",
        "Lock wait timeout exceeded; try restarting transaction",
        "WSREP detected deadlock/conflict and aborted the transaction. Try restarting the transaction",
        "Record has changed since last read in table",
        "40001",
    ]
    .iter()
    .any(|needle| message.contains(needle))
}
