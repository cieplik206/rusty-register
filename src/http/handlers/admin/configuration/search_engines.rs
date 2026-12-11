//! Port of `Webkul\Admin\Http\Controllers\SearchEngineController`.

use laravel::prelude::*;

use crate::product::search::connection;
use crate::support::core;

/// `admin.configuration.search_engines.test_connection`: whether the engine is reachable through
/// the `settings` on screen, `422` when it isn't usable.
pub async fn test_connection(Params(engine): Params<String>) -> laravel::Result<Response> {
    let core = core::current();

    let settings = core.request().input.get("settings").cloned().unwrap_or_default();

    let Some((status, verdict)) = connection::test_connection(&engine, &settings).await? else {
        return Err(laravel::abort(404));
    };

    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::UNPROCESSABLE_ENTITY);

    Ok((status, Json(verdict)).into_response())
}
