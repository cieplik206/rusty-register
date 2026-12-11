//! Port of `Webkul\Admin\Http\Controllers\TinyMCEController`: images the editor uploads.

use std::path::Path;

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::storage;
use serde_json::{Value, json};

use crate::support::core::sanitizer::{self, Sanitizer};
use crate::support::storage::url;
use crate::support::translator::trans;

/// `$storagePath`.
const STORAGE_PATH: &str = "tinymce";

/// `$allowedMimeTypes`.
const ALLOWED_MIME_TYPES: [&str; 6] = [
    "image/gif",
    "image/jpeg",
    "image/jpg",
    "image/png",
    "image/svg+xml",
    "image/webp",
];

#[laravel::input]
#[validate(anyone)]
struct TinyMceUpload {
    file: Option<UploadedFile>,
}

/// `admin.tinymce.upload`: the stored image's URL as `location`, or a `400` with the `error`.
pub async fn upload(request: Request) -> laravel::Result<Response> {
    let file = request
        .validate::<TinyMceUpload>()
        .await
        .ok()
        .and_then(|upload| upload.file);

    match store_media(file).await? {
        Ok(location) => Ok(Json(json!({ "location": location })).into_response()),
        Err(error) => Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": error }))).into_response()),
    }
}

/// `storeMedia()`: the image stored under `tinymce` on the default disk, or why it was refused.
async fn store_media(file: Option<UploadedFile>) -> laravel::Result<Result<String, Value>> {
    let Some(file) = file else {
        return Ok(Err(error("admin::app.components.tinymce.errors.no-file-uploaded")));
    };

    let contents = file.bytes().await?;
    let mime_type = sanitizer::mime_type(&contents);

    if !ALLOWED_MIME_TYPES.contains(&mime_type.as_str()) {
        return Ok(Err(error("admin::app.components.tinymce.errors.invalid-file-type")));
    }

    let extension = Path::new(file.client_name())
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    if !valid_extensions(&mime_type).contains(&extension.as_str()) {
        return Ok(Err(error(
            "admin::app.components.tinymce.errors.file-extension-mismatch",
        )));
    }

    let path = format!("{STORAGE_PATH}/{}", hash_name(&mime_type));

    storage::put(&path, contents).await?;

    if !Sanitizer::new().sanitize_svg(&path, &mime_type).await? {
        return Ok(Err(error("core::app.errors.invalid-svg")));
    }

    Ok(Ok(url(&path)))
}

/// The client extensions each allowed type may carry.
fn valid_extensions(mime_type: &str) -> &'static [&'static str] {
    match mime_type {
        "image/jpeg" | "image/jpg" => &["jpg", "jpeg"],
        "image/png" => &["png"],
        "image/gif" => &["gif"],
        "image/webp" => &["webp"],
        "image/svg+xml" => &["svg"],
        _ => &[],
    }
}

/// `UploadedFile::hashName()`: a random 40-character name with the first extension Symfony's
/// `MimeTypes` lists for the type.
fn hash_name(mime_type: &str) -> String {
    let extension = match mime_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "svg",
    };

    format!("{}.{extension}", laravel::str::random(40))
}

fn error(key: &str) -> Value {
    Value::String(trans(key, &[]))
}
