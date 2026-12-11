//! Port of `Webkul\Core\Helpers\StoredFile`: a stored file found on the private disk, else on the
//! default disk where files lived before they moved off it.

use laravel::prelude::*;
use laravel::storage::{self, Disk};

/// The disks a stored file is looked for on, in order.
fn disk_names() -> [String; 2] {
    ["private".to_owned(), laravel::config().filesystems.default.clone()]
}

/// `disk($path)`: the disk holding the file, else a 404.
pub async fn disk(path: &str) -> laravel::Result<Disk> {
    for name in disk_names() {
        let disk = storage::disk(&name)?;

        if disk.exists(path).await? {
            return Ok(disk);
        }
    }

    Err(laravel::abort(404))
}

/// `download($path, $name)`: the file as an attachment, under `$name` when given.
pub async fn download(path: &str, name: Option<&str>) -> laravel::Result<Response> {
    let mut response = disk(path).await?.download(path)?;

    if let Some(name) = name {
        response = response.name(name.to_owned());
    }

    Ok(response.into_response())
}

/// `inline($path)`: the file shown in the browser.
pub async fn inline(path: &str) -> laravel::Result<Response> {
    Ok(disk(path).await?.response(path)?.into_response())
}

/// `delete($path)`: deletes the file from the first disk holding it.
pub async fn delete(path: &str) -> laravel::Result<bool> {
    for name in disk_names() {
        let disk = storage::disk(&name)?;

        if disk.exists(path).await? {
            disk.delete(path).await?;

            return Ok(true);
        }
    }

    Ok(false)
}
