//! Port of `Webkul\Core\Filesystem\StorageSynchronizer`: copy every file one disk holds onto
//! another, leaving the source untouched.

use std::collections::BTreeMap;

use futures_util::TryStreamExt;
use laravel::storage;

use super::SupportedFilesystem;

/// What a sync did, as the PHP summary array holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncSummary {
    pub source: String,
    pub target: String,
    pub total: usize,
    pub copied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub failures: BTreeMap<String, String>,
}

/// `sync($source, $target, $pretend)`: copy every file the target does not have; a file it
/// already holds is passed over, so an interrupted run is resumed by running it again.
pub async fn sync(source: Option<&str>, target: Option<&str>, pretend: bool) -> laravel::Result<SyncSummary> {
    let source = source.map_or_else(
        || SupportedFilesystem::default_driver().value().to_owned(),
        str::to_owned,
    );
    let target = target.map_or_else(|| laravel::config().filesystems.default.clone(), str::to_owned);

    let mut summary = SyncSummary {
        source: source.clone(),
        target: target.clone(),
        ..SyncSummary::default()
    };

    if source == target {
        return Ok(summary);
    }

    let from = storage::disk(&source)?;
    let to = storage::disk(&target)?;

    let paths: Vec<String> = from.all_files("").try_collect().await?;

    summary.total = paths.len();

    for path in paths {
        if to.exists(&path).await? {
            summary.skipped += 1;
            continue;
        }

        if pretend {
            summary.copied += 1;
            continue;
        }

        match from.copy_to_disk(&to, &path).await {
            Ok(()) => summary.copied += 1,
            Err(error) => {
                summary.failed += 1;
                summary.failures.insert(path, error.to_string());
            }
        }
    }

    Ok(summary)
}

/// `pending($source, $target)`: how many files the target is missing.
pub async fn pending(source: Option<&str>, target: Option<&str>) -> laravel::Result<usize> {
    Ok(sync(source, target, true).await?.copied)
}
