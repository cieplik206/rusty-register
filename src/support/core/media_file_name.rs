//! Port of `Webkul\Core\Helpers\MediaFileName`: safe, unique storage names for uploaded media, on
//! the default disk.

use std::path::Path;

use laravel::storage;
use laravel::str::Str;

use crate::support::php;

/// The longest base name a requested name is cut to.
pub const MAX_LENGTH: usize = 150;

/// How many numbered suffixes `resolve` tries before falling back to a random name.
pub const MAX_COLLISION_ATTEMPTS: usize = 100;

/// The extensions an upload may be stored under.
pub const ALLOWED_EXTENSIONS: [&str; 13] = [
    "avif", "bmp", "gif", "ico", "jpeg", "jpg", "mov", "mp4", "ogg", "ogv", "png", "webm", "webp",
];

/// The extension of an upload whose type is none of the allowed ones.
pub const FALLBACK_EXTENSION: &str = "bin";

/// `sanitize($desiredName)`: the slugged base name, without any directory component, or a random
/// 40-character name when nothing sluggable is left.
pub fn sanitize(desired_name: Option<&str>) -> String {
    let base_name = file_name(desired_name.unwrap_or_default()).ascii().slug();

    if base_name.is_empty() {
        return laravel::str::random(40);
    }

    php::str_limit(&base_name, MAX_LENGTH, "")
}

/// `resolve($directory, $desiredName, $extension)`: a free path in the directory, under the
/// caller's extension.
pub async fn resolve(directory: &str, desired_name: Option<&str>, extension: &str) -> laravel::Result<String> {
    let base_name = sanitize(desired_name);
    let directory = directory.trim_end_matches('/');
    let extension = extension.trim_start_matches('.');

    let path = format!("{directory}/{base_name}.{extension}");
    if !storage::exists(&path).await? {
        return Ok(path);
    }

    for suffix in 1..=MAX_COLLISION_ATTEMPTS {
        let path = format!("{directory}/{base_name}-{suffix}.{extension}");
        if !storage::exists(&path).await? {
            return Ok(path);
        }
    }

    Ok(format!("{directory}/{}.{extension}", laravel::str::random(40)))
}

/// `extension($file)`: the extension to store an upload under, detected from its contents first,
/// then from its client name, never one outside [`ALLOWED_EXTENSIONS`].
pub fn extension(client_name: &str, contents: &[u8]) -> String {
    let guessed = infer::get(contents).map(|kind| kind.extension().to_owned());
    let client = Path::new(client_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_owned);

    [guessed, client]
        .into_iter()
        .flatten()
        .map(|extension| extension.to_lowercase())
        .find(|extension| ALLOWED_EXTENSIONS.contains(&extension.as_str()))
        .unwrap_or_else(|| FALLBACK_EXTENSION.to_owned())
}

/// `rename($currentPath, $desiredName)`: move the file to the requested name in its own
/// directory and return where it lives afterwards.
pub async fn rename(current_path: &str, desired_name: Option<&str>) -> laravel::Result<String> {
    rename_with(current_path, desired_name, async |_| Ok(())).await
}

/// Prepare named variants while the database still points to a readable original.
pub async fn rename_image(current_path: &str, desired_name: Option<&str>) -> laravel::Result<String> {
    rename_with(current_path, desired_name, async |target| {
        crate::image_cache::controller::prepare_renamed(current_path, target).await
    })
    .await
}

async fn rename_with(
    current_path: &str,
    desired_name: Option<&str>,
    before_move: impl AsyncFnOnce(&str) -> laravel::Result<()>,
) -> laravel::Result<String> {
    let Some(desired_name) = desired_name.filter(|name| !name.trim().is_empty()) else {
        return Ok(current_path.to_owned());
    };

    let extension = path_extension(current_path);

    let target_name = match extension {
        "" => sanitize(Some(desired_name)),
        extension => format!("{}.{extension}", sanitize(Some(desired_name))),
    };

    if target_name == php::basename(current_path) {
        return Ok(current_path.to_owned());
    }

    if !storage::exists(current_path).await? {
        return Ok(current_path.to_owned());
    }

    let new_path = resolve(&dirname(current_path), Some(desired_name), extension).await?;

    before_move(&new_path).await?;
    if let Err(error) = storage::move_to(current_path, &new_path).await {
        tracing::error!("Unable to rename media file \"{current_path}\" to \"{new_path}\": {error}");

        return Ok(current_path.to_owned());
    }

    Ok(new_path)
}

/// `pathinfo($path, PATHINFO_FILENAME)`: the base name without its last extension.
pub fn file_name(path: &str) -> String {
    let base = php::basename(path);

    match base.rfind('.') {
        Some(dot) => base[..dot].to_owned(),
        None => base,
    }
}

/// `pathinfo($path, PATHINFO_EXTENSION)`.
fn path_extension(path: &str) -> &str {
    let base = path.trim_end_matches('/').rsplit('/').next().unwrap_or_default();

    base.rfind('.').map_or("", |dot| &base[dot + 1..])
}

/// `dirname($path)`.
fn dirname(path: &str) -> String {
    match path.trim_end_matches('/').rfind('/') {
        Some(0) => "/".to_owned(),
        Some(slash) => path[..slash].to_owned(),
        None => ".".to_owned(),
    }
}
