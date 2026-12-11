//! Port of `Webkul\Core\Jobs\SyncStorage`: the storage sync, run in the background.

use laravel::queue::{Queueable, job};

use super::storage_synchronizer;

/// `SyncStorage::dispatch($source, $target)`: copy whatever the target disk is missing.
#[derive(Queueable)]
pub struct SyncStorage {
    pub source: Option<String>,
    pub target: Option<String>,
}

#[job]
impl SyncStorage {
    /// Copies whatever the target disk is missing, and records what the run did.
    async fn handle(self) -> laravel::Result<()> {
        let summary = storage_synchronizer::sync(self.source.as_deref(), self.target.as_deref(), false).await?;

        tracing::info!(
            source = summary.source,
            target = summary.target,
            total = summary.total,
            copied = summary.copied,
            skipped = summary.skipped,
            failed = summary.failed,
            failures = ?summary.failures,
            "Storage sync finished."
        );

        Ok(())
    }
}
