//! Port of `Webkul\Admin\Http\Controllers\StorageSyncController`: how many files the configured
//! disk is missing, and copying them onto it.

use laravel::prelude::*;
use serde_json::json;

use crate::support::core::filesystem::SupportedFilesystem;
use crate::support::core::filesystem::storage_synchronizer;
use crate::support::core::filesystem::sync_storage::SyncStorage;
use crate::support::translator::trans;

/// `admin.configuration.file_management.sync_status`.
pub async fn status() -> laravel::Result<Json<serde_json::Value>> {
    let driver = SupportedFilesystem::current_driver();

    if !driver.supports_sync() {
        return Ok(Json(json!({ "pending": 0, "local": true })));
    }

    match storage_synchronizer::pending(
        Some(SupportedFilesystem::default_driver().value()),
        Some(driver.value()),
    )
    .await
    {
        Ok(pending) => Ok(Json(
            json!({ "pending": pending, "local": false, "unreachable": false }),
        )),
        Err(error) => {
            tracing::error!("{error}");

            Ok(Json(json!({ "pending": 0, "local": false, "unreachable": true })))
        }
    }
}

/// `admin.configuration.file_management.sync`: the sync queued, `422` while the files are served
/// from the site itself.
pub async fn sync() -> laravel::Result<Response> {
    let driver = SupportedFilesystem::current_driver();

    if !driver.supports_sync() {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "message": trans("admin::app.configuration.index.file-management.general.settings.sync.local", &[]),
            })),
        )
            .into_response());
    }

    SyncStorage {
        source: Some(SupportedFilesystem::default_driver().value().to_owned()),
        target: Some(driver.value().to_owned()),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({
        "message": trans("admin::app.configuration.index.file-management.general.settings.sync.started", &[]),
    }))
    .into_response())
}
