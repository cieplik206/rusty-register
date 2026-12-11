//! Port of `Webkul\Admin\Http\Controllers\CacheManagementController`.

use laravel::prelude::*;
use serde_json::json;

use crate::admin::cache_manager::CacheManagerService;
use crate::http::validation::validate;
use crate::support::core;

/// `admin.configuration.cache_management.execute`: runs a cache action, `422` when it fails.
pub async fn execute(cache_manager: Inject<CacheManagerService>) -> laravel::Result<Response> {
    let core = core::current();

    let input = serde_json::Value::Object(core.request().input.clone());

    validate(&input, &[("action", "required|string")]).await?;

    let result = cache_manager
        .execute(input["action"].as_str().unwrap_or_default())
        .await;

    let status = if result.success {
        StatusCode::OK
    } else {
        StatusCode::UNPROCESSABLE_ENTITY
    };

    Ok((
        status,
        Json(json!({
            "success": result.success,
            "message": result.message,
            "output": result.output,
            "command": result.command,
        })),
    )
        .into_response())
}
