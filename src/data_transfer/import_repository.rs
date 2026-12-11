//! Port of `Webkul\DataTransfer\Repositories\ImportRepository`.

use serde_json::Value;

use crate::models::data_transfer::Import;
use crate::support::core::repositories::{create_row, delete_row, update_row};

/// The PHP class the repository's events and cache are named by.
pub const REPOSITORY: &str = "Webkul\\DataTransfer\\Repositories\\ImportRepository";

/// `Import::$fillable`.
const FILLABLE: [&str; 19] = [
    "state",
    "process_in_queue",
    "type",
    "action",
    "validation_strategy",
    "allowed_errors",
    "processed_rows_count",
    "invalid_rows_count",
    "errors_count",
    "errors",
    "field_separator",
    "file_path",
    "images_directory_path",
    "image_source",
    "images_archive_name",
    "error_file_path",
    "summary",
    "started_at",
    "completed_at",
];

/// `ImportRepository::create($data)`.
pub async fn create(data: &Value) -> laravel::Result<Import> {
    let id = create_row(REPOSITORY, "imports", &FILLABLE, data).await?;

    find_or_fail(id).await
}

/// `ImportRepository::update($data, $id)`.
pub async fn update(data: &Value, id: u32) -> laravel::Result<Import> {
    update_row(REPOSITORY, "imports", &FILLABLE, data, u64::from(id)).await?;

    find_or_fail(u64::from(id)).await
}

/// `ImportRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    delete_row(REPOSITORY, "imports", u64::from(id)).await
}

async fn find_or_fail(id: u64) -> laravel::Result<Import> {
    Import::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}
