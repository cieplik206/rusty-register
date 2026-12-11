//! Bagisto's `Webkul\Sitemap` package: the sitemaps generated for the storefront.

pub mod jobs;
mod writer;

use laravel::storage;
use serde_json::Value;

use crate::models::sitemap::Sitemap;
use crate::support::core::repositories::{create_row, update_row};

const REPOSITORY: &str = "Webkul\\Sitemap\\Repositories\\SitemapRepository";

/// `Sitemap::$fillable`.
const FILLABLE: [&str; 4] = ["additional", "file_name", "generated_at", "path"];

/// The channel ids a request lists under `channels`.
fn channel_ids(data: &Value) -> Vec<u32> {
    data.get("channels")
        .and_then(Value::as_array)
        .map(|channels| {
            channels
                .iter()
                .filter_map(|channel| match channel {
                    Value::Number(number) => number.as_u64(),
                    Value::String(text) => text.parse().ok(),
                    _ => None,
                })
                .filter_map(|id| u32::try_from(id).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Port of `Webkul\Sitemap\Repositories\SitemapRepository::create`: the sitemap with its channels.
pub async fn create(data: &Value) -> laravel::Result<Sitemap> {
    let id = create_row(REPOSITORY, "sitemaps", &FILLABLE, data).await?;
    let sitemap = Sitemap::find_or_fail(u32::try_from(id).unwrap_or_default()).await?;

    sitemap.channels().sync(channel_ids(data)).await?;

    Ok(sitemap)
}

/// Port of `Webkul\Sitemap\Repositories\SitemapRepository::update`: the sitemap with its channels.
pub async fn update(data: &Value, id: u32) -> laravel::Result<Sitemap> {
    Sitemap::find_or_fail(id).await?;

    update_row(REPOSITORY, "sitemaps", &FILLABLE, data, id.into()).await?;

    let sitemap = Sitemap::find_or_fail(id).await?;

    sitemap.channels().sync(channel_ids(data)).await?;

    Ok(sitemap)
}

/// `SitemapRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    crate::support::core::repositories::delete_row(REPOSITORY, "sitemaps", id.into()).await
}

/// Port of `Webkul\Sitemap\Models\Sitemap::deleteFromStorage`: removes the files the last
/// generation wrote, per channel and the legacy top-level ones.
pub async fn delete_from_storage(sitemap: &Sitemap) -> laravel::Result<()> {
    let Some(additional) = sitemap
        .additional
        .as_ref()
        .filter(|additional| crate::support::core::config::is_truthy(additional))
    else {
        return Ok(());
    };

    let disk = storage::disk("public")?;

    let paths = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(Value::as_array)
            .map(|paths| {
                paths
                    .iter()
                    .filter_map(|path| path.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let index = |value: Option<&Value>| -> Option<String> {
        value
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty() && *path != "0")
            .map(str::to_owned)
    };

    let mut files = Vec::new();

    let channels: Vec<&Value> = match additional.get("channels") {
        Some(Value::Object(channels)) => channels.values().collect(),
        Some(Value::Array(channels)) => channels.iter().collect(),
        _ => Vec::new(),
    };

    for channel in channels {
        files.extend(paths(channel.get("sitemaps")));
        files.extend(index(channel.get("index")));
    }

    files.extend(paths(additional.get("sitemaps")));
    files.extend(index(additional.get("index")));

    for path in files {
        if disk.exists(&path).await? {
            disk.delete(&path).await?;
        }
    }

    Ok(())
}

/// Bagisto's `clean_path($path)`: the path's non-empty segments joined by `/`.
pub fn clean_path(path: &str) -> String {
    path.split('/')
        .filter(|segment| !segment.is_empty() && *segment != "0")
        .collect::<Vec<_>>()
        .join("/")
}

/// Port of `Sitemap::getIndexFileNameAttribute`: the sitemap's path and file name.
pub fn index_file_name(sitemap: &Sitemap) -> String {
    clean_path(&format!("{}/{}", sitemap.path, sitemap.file_name))
}
