//! Port of `Webkul\DataTransfer\Helpers\Import`: the states an import moves through, and what
//! the import screen reads of one.

use serde_json::{Value, json};

pub use super::import_helper::ImportHelper;
use crate::models::data_transfer::{Import, ImportBatch};
use crate::support::core::config;

pub const STATE_PENDING: &str = "pending";
pub const STATE_VALIDATING: &str = "validating";
pub const STATE_VALIDATED: &str = "validated";
pub const STATE_DOWNLOADING: &str = "downloading";
pub const STATE_PROCESSING: &str = "processing";
pub const STATE_PROCESSED: &str = "processed";
pub const STATE_LINKING: &str = "linking";
pub const STATE_LINKED: &str = "linked";
pub const STATE_INDEXING: &str = "indexing";
pub const STATE_INDEXED: &str = "indexed";
pub const STATE_COMPLETED: &str = "completed";

pub const VALIDATION_STRATEGY_SKIP_ERRORS: &str = "skip-errors";
pub const VALIDATION_STRATEGY_STOP_ON_ERROR: &str = "stop-on-errors";

pub const ACTION_APPEND: &str = "append";
pub const ACTION_DELETE: &str = "delete";

/// Images are given as links in the file, fetched before any row is written.
pub const IMAGE_SOURCE_URL: &str = "url";

/// Images come in an archive uploaded with the import.
pub const IMAGE_SOURCE_UPLOAD: &str = "upload";

/// Images are read from a directory on the server.
pub const IMAGE_SOURCE_DIRECTORY: &str = "directory";

/// `ERROR_ROWS_PREVIEW`: the row numbers an error message lists before it counts the rest.
pub const ERROR_ROWS_PREVIEW: usize = 10;

/// `ERROR_MESSAGES_PREVIEW`: the error messages an import keeps before it counts the rest.
pub const ERROR_MESSAGES_PREVIEW: usize = 10;

/// `Webkul\DataTransfer\Helpers\Importers\Product\Importer`, the one importer that uses
/// `DownloadsImages` and needs linking and indexing.
const PRODUCT_IMPORTER: &str = "Webkul\\DataTransfer\\Helpers\\Importers\\Product\\Importer";

/// `config('importers')`: the import types and their importers.
pub fn importers() -> serde_json::Map<String, Value> {
    config::get("importers")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The importer class `config("importers.{$type}.importer")` names.
pub fn importer(import_type: &str) -> Option<String> {
    importers()
        .get(import_type)?
        .get("importer")?
        .as_str()
        .map(str::to_owned)
}

/// `Import::typeSupportsImages($type)`: whether the type's importer deals with images at all.
pub fn type_supports_images(import_type: Option<&str>) -> bool {
    import_type
        .and_then(importer)
        .is_some_and(|importer| importer == PRODUCT_IMPORTER)
}

/// `Import::isInProgress($state)`: whether an import is part-way through a phase.
pub fn is_in_progress(state: Option<&str>) -> bool {
    state.is_some_and(|state| {
        [
            STATE_VALIDATING,
            STATE_DOWNLOADING,
            STATE_PROCESSING,
            STATE_LINKING,
            STATE_INDEXING,
        ]
        .contains(&state)
    })
}

/// `hasImagePhase()`: only images given as links have to be fetched before the rows are written.
pub fn has_image_phase(import: &Import) -> bool {
    type_supports_images(Some(&import.r#type))
        && import.action != ACTION_DELETE
        && import.image_source == IMAGE_SOURCE_URL
}

/// `isValid()`: an import within its error limit with rows left once the invalid ones are
/// dropped.
pub fn is_valid(import: &Import) -> bool {
    if is_error_limit_exceeded(import) {
        return false;
    }

    import.processed_rows_count > import.invalid_rows_count
}

/// `isErrorLimitExceeded()`.
pub fn is_error_limit_exceeded(import: &Import) -> bool {
    import.validation_strategy == VALIDATION_STRATEGY_STOP_ON_ERROR && import.errors_count > import.allowed_errors
}

/// `isLinkingRequired()`: `AbstractImporter::isLinkingRequired()` of the type's importer.
pub fn is_linking_required(import: &Import) -> bool {
    import.action != ACTION_DELETE && importer(&import.r#type).is_some_and(|importer| importer == PRODUCT_IMPORTER)
}

/// `isIndexingRequired()`: `AbstractImporter::isIndexingRequired()` of the type's importer.
pub fn is_indexing_required(import: &Import) -> bool {
    is_linking_required(import)
}

/// `stats($state)`: how many of the import's batches reached the state, and what they did.
pub async fn stats(import: &Import, state: &str) -> laravel::Result<Value> {
    let batches = ImportBatch::query()
        .filter(ImportBatch::import_id.eq(import.id))
        .get()
        .await?;

    let total = batches.len();
    let in_state: Vec<&ImportBatch> = batches.iter().filter(|batch| batch.state == state).collect();
    let completed = in_state.len();

    // `round()` gives PHP a float, which `json_encode` keeps as one.
    let progress = if total > 0 {
        json!((completed as f64 / total as f64 * 100.0).round())
    } else {
        json!(0)
    };

    // `SUM(COALESCE(CAST(... AS SIGNED), 0))`, which PDO reads as a numeric string.
    let summary = if in_state.is_empty() {
        json!({ "created": 0, "updated": 0, "deleted": 0 })
    } else {
        let sum = |key: &str| {
            in_state
                .iter()
                .map(|batch| summary_count(batch.summary.as_ref(), key))
                .sum::<i64>()
                .to_string()
        };

        json!({ "created": sum("created"), "updated": sum("updated"), "deleted": sum("deleted") })
    };

    Ok(json!({
        "batches": {
            "total": total,
            "completed": completed,
            "remaining": total - completed,
            "failed": batches.iter().filter(|batch| batch.state == STATE_PENDING).count(),
        },
        "progress": progress,
        "summary": summary,
    }))
}

/// `COALESCE(CAST(json_unquote(json_extract(summary, '$."key"')) AS SIGNED), 0)`.
pub(crate) fn summary_count(summary: Option<&Value>, key: &str) -> i64 {
    match summary.and_then(|summary| summary.get(key)) {
        Some(Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|number| number as i64))
            .unwrap_or_default(),
        Some(Value::String(text)) => {
            let digits: String = text
                .trim_start()
                .chars()
                .enumerate()
                .take_while(|(index, character)| character.is_ascii_digit() || (*index == 0 && *character == '-'))
                .map(|(_, character)| character)
                .collect();

            digits.parse().unwrap_or_default()
        }
        Some(Value::Bool(flag)) => i64::from(*flag),
        _ => 0,
    }
}
