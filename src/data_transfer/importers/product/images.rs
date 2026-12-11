//! Port of `Webkul\DataTransfer\Helpers\Importers\Concerns\DownloadsImages`, with the product
//! importer's `resolveImage()` helpers: an import whose images are links has them fetched into
//! its folder before processing, in browser driven waves or by a queued batch, and keeps what it
//! fetched in a manifest of each link's outcome.

use std::io::Cursor;
use std::net::{IpAddr, SocketAddr};

use laravel::http::client::{self, reqwest};
use laravel::queue::{self, BatchId};
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};

use super::php;
use super::{Row, batch_rows};
use crate::data_transfer::import::{IMAGE_SOURCE_UPLOAD, IMAGE_SOURCE_URL};
use crate::data_transfer::jobs::{DownloadImages, MergeImageFragments};
use crate::data_transfer::source::{php_string, php_truthy};
use crate::models::data_transfer::{Import, ImportBatch};
use crate::support::php as php_support;

/// `IMAGE_DOWNLOAD_CHUNK_SIZE`: the links fetched by a wave or a queued job.
pub const IMAGE_DOWNLOAD_CHUNK_SIZE: usize = 25;

/// `MAX_IMAGE_BYTES`.
pub const MAX_IMAGE_BYTES: usize = 10_485_760;

/// `IMAGE_REQUEST_TIMEOUT`, in seconds.
pub const IMAGE_REQUEST_TIMEOUT: i64 = 15;

/// An image the import can read: the disk and path of the file (`resolveDiskImage()`, which
/// gives the file's absolute path and the name it came with).
pub struct ResolvedImage {
    disk: &'static str,
    path: String,
}

impl ResolvedImage {
    /// The image's contents (`new UploadedFile($image['path'], $image['name'])`).
    pub async fn read(&self) -> laravel::Result<Vec<u8>> {
        let contents = storage::disk(self.disk)?.get_with_limit(&self.path, u64::MAX).await?;

        Ok(contents.to_vec())
    }
}

/// `resolveImage($image, $manifest)`: the image where the import's image source keeps it.
pub async fn resolve_image(
    import: &Import,
    image: &str,
    manifest: &Map<String, Value>,
) -> laravel::Result<Option<ResolvedImage>> {
    match import.image_source.as_str() {
        IMAGE_SOURCE_URL => resolve_downloaded_image(manifest, image).await,
        IMAGE_SOURCE_UPLOAD => resolve_disk_image("private", format!("imports/{}/images/{image}", import.id)).await,
        _ => {
            let directory = import.images_directory_path.clone().unwrap_or_default();

            resolve_disk_image("local", format!("import/{directory}/{image}")).await
        }
    }
}

/// `resolveDownloadedImage($manifest, $url)`: the file a link was fetched into.
async fn resolve_downloaded_image(manifest: &Map<String, Value>, url: &str) -> laravel::Result<Option<ResolvedImage>> {
    let Some(entry) = manifest.get(url).filter(|entry| php_truthy(entry)) else {
        return Ok(None);
    };

    if entry.get("status").and_then(Value::as_str) != Some("downloaded") {
        return Ok(None);
    }

    let path = entry.get("path").ok_or_else(|| php::undefined_key("path"))?;

    entry.get("name").ok_or_else(|| php::undefined_key("name"))?;

    resolve_disk_image("private", php_string(path)).await
}

/// `resolveDiskImage($disk, $path, $name)`.
async fn resolve_disk_image(disk: &'static str, path: String) -> laravel::Result<Option<ResolvedImage>> {
    if !storage::disk(disk)?.exists(&path).await? {
        return Ok(None);
    }

    Ok(Some(ResolvedImage { disk, path }))
}

/// `buildImageManifest()`: every link of the import's rows, pending, unless a manifest exists.
pub async fn build_image_manifest(import: &Import) -> laravel::Result<Map<String, Value>> {
    if let Some(existing) = read_image_manifest(import).await? {
        return Ok(existing);
    }

    let mut manifest = Map::new();

    for row in all_import_rows(import).await? {
        for url in remote_image_urls(&row) {
            if manifest.contains_key(&url) {
                continue;
            }

            manifest.insert(url, json!({ "status": "pending" }));
        }
    }

    write_image_manifest(import, &manifest).await?;

    Ok(manifest)
}

/// `downloadImagesBatch()`: the next wave of pending links fetched.
pub async fn download_images_batch(import: &Import) -> laravel::Result<Value> {
    let mut manifest = build_image_manifest(import).await?;

    let pending = pending_urls(&manifest);

    if pending.is_empty() {
        return Ok(image_progress(&manifest));
    }

    for url in pending.into_iter().take(IMAGE_DOWNLOAD_CHUNK_SIZE) {
        let entry = fetch_image(import, &url).await;

        manifest.insert(url, entry);
    }

    write_image_manifest(import, &manifest).await?;

    Ok(image_progress(&manifest))
}

/// `queueImageDownload()`: the pending links fetched by a queued batch of jobs, merged when the
/// batch ends. Returns how many links the manifest has, or zero when none is pending.
pub async fn queue_image_download(import: &Import) -> laravel::Result<i64> {
    let manifest = build_image_manifest(import).await?;

    let pending = pending_urls(&manifest);
    let total = manifest.len() as i64;

    if pending.is_empty() {
        return Ok(0);
    }

    storage::disk("private")?
        .delete_directory(&image_fragment_dir(import))
        .await?;

    let import_id = import.id;

    let jobs: Vec<DownloadImages> = pending
        .chunks(IMAGE_DOWNLOAD_CHUNK_SIZE)
        .enumerate()
        .map(|(chunk_index, urls)| DownloadImages {
            import_id,
            urls: urls.to_vec(),
            chunk_index,
        })
        .collect();

    let batch_id = queue::batch(jobs)
        .name(format!("import-images-{import_id}"))
        .allow_failures()
        .finally(MergeImageFragments { import_id })
        .await?;

    storage::disk("private")?
        .put(&image_batch_id_path(import), batch_id.to_string())
        .await?;

    Ok(total)
}

/// `downloadImageUrls($urls)`: a queued job's links fetched.
pub async fn download_image_urls(import: &Import, urls: &[String]) -> Map<String, Value> {
    let mut entries = Map::new();

    for url in urls {
        entries.insert(url.clone(), fetch_image(import, url).await);
    }

    entries
}

/// `hasImageFragment($chunkIndex)`.
pub async fn has_image_fragment(import: &Import, chunk_index: usize) -> laravel::Result<bool> {
    storage::disk("private")?
        .exists(&format!("{}/{chunk_index}.json", image_fragment_dir(import)))
        .await
}

/// `writeImageFragment($chunkIndex, $fragment)`.
pub async fn write_image_fragment(
    import: &Import,
    chunk_index: usize,
    fragment: &Map<String, Value>,
) -> laravel::Result<()> {
    storage::disk("private")?
        .put(
            &format!("{}/{chunk_index}.json", image_fragment_dir(import)),
            Value::Object(fragment.clone()).to_string(),
        )
        .await
}

/// `mergeImageFragments()`: what the queued jobs fetched written into the manifest.
pub async fn merge_image_fragments(import: &Import) -> laravel::Result<()> {
    let disk = storage::disk("private")?;
    let mut manifest = read_image_manifest(import).await?.unwrap_or_default();

    for fragment in image_fragments(import).await? {
        for (url, entry) in fragment {
            manifest.insert(url, entry);
        }
    }

    write_image_manifest(import, &manifest).await?;

    disk.delete_directory(&image_fragment_dir(import)).await
}

/// `queuedImageProgress()`.
pub async fn queued_image_progress(import: &Import) -> laravel::Result<Value> {
    let manifest = read_image_manifest(import).await?.unwrap_or_default();

    let done: usize = image_fragments(import).await?.iter().map(Map::len).sum();

    let settled = manifest
        .values()
        .filter(|entry| entry_status(entry, "pending") != "pending")
        .count();

    let total = manifest.len();
    let processed = total.min(done.max(settled));

    let downloaded = manifest
        .values()
        .filter(|entry| entry_status(entry, "") == "downloaded")
        .count();

    Ok(json!({
        "total": total,
        "processed": processed,
        "downloaded": downloaded,
        "failed": processed.saturating_sub(downloaded),
        "progress": progress(processed, total),
        "done": total == 0 || processed >= total || image_batch_settled(import).await?,
    }))
}

/// The fragments the queued jobs wrote, in the order the disk lists them.
async fn image_fragments(import: &Import) -> laravel::Result<Vec<Map<String, Value>>> {
    let disk = storage::disk("private")?;

    let files: Vec<String> = disk
        .files(&image_fragment_dir(import))
        .try_collect()
        .await
        .unwrap_or_default();

    let mut fragments = Vec::new();

    for file in files {
        let contents = disk.get(&file).await?;

        fragments.push(
            serde_json::from_slice::<Value>(&contents)
                .ok()
                .and_then(|fragment| fragment.as_object().cloned())
                .unwrap_or_default(),
        );
    }

    Ok(fragments)
}

/// `remoteImageUrls($rowData)`: the row's images that are links.
fn remote_image_urls(row: &Row) -> Vec<String> {
    if php::is_empty(row, "images") {
        return Vec::new();
    }

    php::text_or_empty(row, "images")
        .split(',')
        .map(php::trim)
        .filter(|image| is_remote_image(image))
        .map(str::to_owned)
        .collect()
}

/// `allImportRows()`: the rows of every batch of the import.
async fn all_import_rows(import: &Import) -> laravel::Result<Vec<Row>> {
    let batches = ImportBatch::query()
        .filter(ImportBatch::import_id.eq(import.id))
        .get()
        .await?;

    Ok(batches.iter().flat_map(batch_rows).collect())
}

/// `fetchImage($url)`: the link fetched from an address it resolves to that is public, without
/// following redirects, into the import's downloads folder; or why it could not be.
async fn fetch_image(import: &Import, url: &str) -> Value {
    let addresses = safe_addresses_for(url).await;

    if addresses.is_empty() {
        return json!({ "status": "failed", "reason": "unsafe-host" });
    }

    let fetched = async {
        let parsed = reqwest::Url::parse(url).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let host = parsed.host_str().unwrap_or_default().to_owned();
        let port = parsed.port_or_known_default().unwrap_or(80);
        let pinned: Vec<SocketAddr> = addresses
            .iter()
            .map(|address| SocketAddr::new(*address, port))
            .collect();

        let response = client::get(url)
            .timeout(IMAGE_REQUEST_TIMEOUT.seconds())
            .configure_transport(move |transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .resolve_to_addrs(&host, &pinned)
            })
            .await?;

        if !response.successful() {
            return Ok(json!({
                "status": "failed",
                "reason": format!("http-{}", response.status().as_u16()),
            }));
        }

        let contents = response.bytes();

        if contents.len() > MAX_IMAGE_BYTES {
            return Ok(json!({ "status": "failed", "reason": "too-large" }));
        }

        let Some(extension) = image_extension(contents) else {
            return Ok(json!({ "status": "failed", "reason": "not-an-image" }));
        };

        store_image(import, url, contents, extension).await
    }
    .await;

    fetched.unwrap_or_else(|_: laravel::Error| json!({ "status": "failed", "reason": "unreachable" }))
}

/// `getimagesizefromstring()` and `image_type_to_extension($type, false)`: the extension of an
/// image whose size can be read, `None` for anything else.
fn image_extension(contents: &[u8]) -> Option<&'static str> {
    let reader = image::ImageReader::new(Cursor::new(contents))
        .with_guessed_format()
        .ok()?;

    let format = reader.format()?;

    reader.into_dimensions().ok()?;

    Some(match format {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::WebP => "webp",
        image::ImageFormat::Bmp => "bmp",
        image::ImageFormat::Ico => "ico",
        image::ImageFormat::Tiff => "tiff",
        _ => "jpg",
    })
}

/// `storeImage($url, $contents, $dimensions)`: saved under the hash of its link.
async fn store_image(import: &Import, url: &str, contents: &[u8], extension: &str) -> laravel::Result<Value> {
    let name = format!("{}.{extension}", hex::encode(Sha1::digest(url.as_bytes())));
    let path = format!("{}/{name}", image_download_dir(import));

    storage::disk("private")?.put(&path, contents.to_vec()).await?;

    let url_path = reqwest::Url::parse(url)
        .map(|parsed| parsed.path().to_owned())
        .unwrap_or_default();
    let base_name = php_support::basename(&url_path);

    Ok(json!({
        "status": "downloaded",
        "path": path,
        "name": if base_name.is_empty() { name } else { base_name },
    }))
}

/// `isRemoteImage($image)`: an `http` or `https` link.
pub fn is_remote_image(image: &str) -> bool {
    let lower = image.to_ascii_lowercase();

    lower.starts_with("http://") || lower.starts_with("https://")
}

/// `safeAddressesFor($url)`: the addresses an `http` or `https` link's host resolves to, when
/// all of them are public; none otherwise.
async fn safe_addresses_for(url: &str) -> Vec<IpAddr> {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return Vec::new();
    };

    let Some(host) = parsed.host_str().filter(|host| !host.is_empty()) else {
        return Vec::new();
    };

    if !matches!(parsed.scheme(), "http" | "https") {
        return Vec::new();
    }

    // `parse_url()` keeps an IPv6 host in its brackets, which neither `filter_var()` nor the
    // resolver reads as an address.
    if host.starts_with('[') {
        return Vec::new();
    }

    let addresses: Vec<IpAddr> = match host.parse::<IpAddr>() {
        Ok(address) => vec![address],
        Err(_) => match tokio::net::lookup_host((host, 0)).await {
            Ok(resolved) => resolved.map(|address| address.ip()).collect(),
            Err(_) => Vec::new(),
        },
    };

    if addresses.is_empty() || !addresses.iter().all(|address| is_public(*address)) {
        return Vec::new();
    }

    addresses
}

/// `filter_var($address, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE | FILTER_FLAG_NO_RES_RANGE)`.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            let [first, second, ..] = address.octets();

            let private =
                first == 10 || (first == 172 && (16..=31).contains(&second)) || (first == 192 && second == 168);
            let reserved = first == 0 || first == 127 || (first == 169 && second == 254) || first >= 240;

            !private && !reserved
        }
        IpAddr::V6(address) => {
            let segments = address.segments();

            let private = (segments[0] & 0xfe00) == 0xfc00;
            let reserved = address.is_loopback()
                || address.is_unspecified()
                || (segments[..5] == [0; 5] && segments[5] == 0xffff)
                || (segments[0] & 0xffc0) == 0xfe80;

            !private && !reserved
        }
    }
}

/// `imageProgress($manifest)`.
fn image_progress(manifest: &Map<String, Value>) -> Value {
    let total = manifest.len();

    let settled: Vec<&Value> = manifest
        .values()
        .filter(|entry| entry_status(entry, "pending") != "pending")
        .collect();

    let processed = settled.len();
    let downloaded = settled
        .iter()
        .filter(|entry| entry_status(entry, "") == "downloaded")
        .count();

    json!({
        "total": total,
        "processed": processed,
        "downloaded": downloaded,
        "failed": processed - downloaded,
        "progress": progress(processed, total),
        "done": processed >= total,
    })
}

/// `$total > 0 ? (int) floor($processed / $total * 100) : 100`.
fn progress(processed: usize, total: usize) -> i64 {
    if total == 0 {
        return 100;
    }

    (processed as f64 / total as f64 * 100.0).floor() as i64
}

/// The links of the manifest still pending.
fn pending_urls(manifest: &Map<String, Value>) -> Vec<String> {
    manifest
        .iter()
        .filter(|(_, entry)| entry_status(entry, "pending") == "pending")
        .map(|(url, _)| url.clone())
        .collect()
}

/// `$entry['status'] ?? $default`.
fn entry_status<'a>(entry: &'a Value, default: &'a str) -> &'a str {
    match entry.get("status") {
        Some(Value::Null) | None => default,
        Some(status) => status.as_str().unwrap_or_default(),
    }
}

fn image_download_dir(import: &Import) -> String {
    format!("imports/{}/processed/downloads", import.id)
}

fn image_fragment_dir(import: &Import) -> String {
    format!("imports/{}/processed/image-fragments", import.id)
}

fn image_manifest_path(import: &Import) -> String {
    format!("imports/{}/processed/image-manifest.json", import.id)
}

fn image_batch_id_path(import: &Import) -> String {
    format!("imports/{}/processed/image-batch-id.txt", import.id)
}

/// `imageBatchSettled()`: the queued batch is gone, finished or cancelled.
async fn image_batch_settled(import: &Import) -> laravel::Result<bool> {
    let disk = storage::disk("private")?;
    let path = image_batch_id_path(import);

    if !disk.exists(&path).await? {
        return Ok(false);
    }

    let contents = disk.get(&path).await?;

    let Ok(batch_id) = String::from_utf8_lossy(&contents).trim().parse::<BatchId>() else {
        return Ok(true);
    };

    Ok(match queue::find_batch(batch_id).await? {
        Some(batch) => batch.is_finished() || batch.is_cancelled(),
        None => true,
    })
}

/// `readImageManifest()`.
pub async fn read_image_manifest(import: &Import) -> laravel::Result<Option<Map<String, Value>>> {
    let disk = storage::disk("private")?;
    let path = image_manifest_path(import);

    if !disk.exists(&path).await? {
        return Ok(None);
    }

    let contents = disk.get(&path).await?;

    Ok(Some(
        serde_json::from_slice::<Value>(&contents)
            .ok()
            .and_then(|manifest| manifest.as_object().cloned())
            .unwrap_or_default(),
    ))
}

/// `writeImageManifest($manifest)`.
async fn write_image_manifest(import: &Import, manifest: &Map<String, Value>) -> laravel::Result<()> {
    storage::disk("private")?
        .put(
            &image_manifest_path(import),
            Value::Object(manifest.clone()).to_string(),
        )
        .await
}
