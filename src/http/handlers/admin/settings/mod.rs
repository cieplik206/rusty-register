//! `Webkul\Admin\Http\Controllers\Settings`: the admin panel's settings.

pub mod channels;
pub mod currencies;
pub mod exchange_rates;
pub mod imports;
pub mod inventory_sources;
pub mod locales;
pub mod roles;
pub mod taxes;
pub mod users;

use laravel::http::UploadedFile;
use laravel::prelude::*;
use serde_json::Value;

use crate::data_grid::{DataGrid, GridResponse};
use crate::support::core;
use crate::support::core::repositories::Upload;

/// `datagrid(Grid::class)->process()`: the grid's JSON, or its export as a download, for the
/// current request's input.
pub async fn datagrid(mut grid: DataGrid) -> laravel::Result<Response> {
    let input = Value::Object(core::current().request().input.clone());

    match grid.process(input).await? {
        GridResponse::Json(payload) => Ok(Json(payload).into_response()),
        GridResponse::Download(download) => {
            let csv = download.export.to_csv().await?;

            Ok(csv.into_response().with_headers([
                ("content-type", "text/csv; charset=UTF-8".to_owned()),
                (
                    "content-disposition",
                    format!("attachment; filename=\"{}\"", download.file_name),
                ),
            ]))
        }
    }
}

/// The request's uploads as the repositories store them.
pub async fn uploads(files: Option<Vec<UploadedFile>>) -> laravel::Result<Vec<Upload>> {
    let mut uploads = Vec::new();

    for file in files.unwrap_or_default() {
        uploads.push(Upload {
            client_name: file.client_name().to_owned(),
            contents: file.bytes().await?,
        });
    }

    Ok(uploads)
}

/// `new JsonResponse(['message' => trans($key)])`.
pub fn message(key: &str) -> Json<Value> {
    Json(serde_json::json!({ "message": crate::support::translator::trans(key, &[]) }))
}

/// `request()->only($keys)`: the request's input of these keys, leaving out those it lacks.
pub fn request_only(keys: &[&str]) -> Value {
    let core = core::current();
    let input = &core.request().input;

    Value::Object(
        keys.iter()
            .filter_map(|key| Some(((*key).to_owned(), input.get(*key)?.clone())))
            .collect(),
    )
}
