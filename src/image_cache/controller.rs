//! Port of `packages/Webkul/ImageCache/src/Http/Controllers/ImageCacheController.php` and of the
//! `imagecache` route `ImageCacheServiceProvider::bootImageCache` registers.
//!
//! PHP registers the route on the router itself, outside every middleware group, under each path
//! the provider booted with. The routes of a Rust application are fixed once it is built, so the
//! route is the global middleware [`serve`], which answers `{route}/{template}/{filename}` for
//! every path [`super::boot`] registered and passes any other request on to the router.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use laravel::axum::http::Method;
use laravel::http::client;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::time::ToSpan;
use md5::{Digest, Md5};
use serde_json::{Map, Value, json};

use super::{
    BoxFuture, DefaultDisk, FilesystemOperationFailed, Image, ImageDisk, RemoteImages, UnprocessableImage,
    UnreadableImage, registry, report_throttled,
};
use crate::models::product::ProductImage;
use crate::models::user::Admin;
use crate::support::core::{self, RequestInfo, config, sanitizer};
use crate::support::php;

/// `ImageCacheController::BAGISTO_LOGO`.
const BAGISTO_LOGO: &str = "https://updates.bagisto.com/bagisto.png";

/// `LOGO_UNREACHABLE_KEY`: the cache key remembering that the Bagisto logo could not be fetched.
const LOGO_UNREACHABLE_KEY: &str = "imagecache.logo-unreachable";

/// `LOGO_RETRY_MINUTES`.
const LOGO_RETRY_MINUTES: i64 = 10;

/// `FETCH_TIMEOUT`: seconds a remote fetch may wait.
const FETCH_TIMEOUT: i64 = 3;

/// `SERVABLE_MIME_TYPES`: the image types the cache serves.
const SERVABLE_MIME_TYPES: [&str; 9] = [
    "image/avif",
    "image/bmp",
    "image/gif",
    "image/jpeg",
    "image/png",
    "image/vnd.microsoft.icon",
    "image/webp",
    "image/x-icon",
    "image/x-ms-bmp",
];

/// `PROCESSABLE_MIME_TYPES`: the servable types the image driver can process through a template.
const PROCESSABLE_MIME_TYPES: [&str; 6] = [
    "image/avif",
    "image/bmp",
    "image/gif",
    "image/jpeg",
    "image/png",
    "image/webp",
];

/// `InstalledPackages::PACKAGES_PATH`.
const PACKAGES_PATH: &str = "packages/Webkul";

/// The `imagecache` route: answers `GET {route}/{template}/{filename}` under every path the image
/// cache booted with, the filename matching `[ \w\.\/\-\@\(\)\=]+`.
#[middleware]
pub async fn serve(request: Request, next: Next) -> laravel::Result<Response> {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return Ok(next.run(request).await);
    }

    let path = php::rawurldecode(request.path().trim_start_matches('/'));

    let matched = super::routes().into_iter().find_map(|route| {
        let (template, filename) = path.strip_prefix(&format!("{route}/"))?.split_once('/')?;

        (!template.is_empty() && is_filename(filename)).then(|| (template.to_owned(), filename.to_owned()))
    });

    match matched {
        Some((template, filename)) => get_response(&request, &template, &filename).await,
        None => Ok(next.run(request).await),
    }
}

/// The route's `filename` pattern, `[ \w\.\/\-\@\(\)\=]+`.
fn is_filename(filename: &str) -> bool {
    !filename.is_empty()
        && filename
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" _./-@()=".contains(&byte))
}

/// `getResponse($template, $filename)`: the response for the requested image. A missing image's
/// error page renders with the channel's theme, which `core()` resolves from the request's host.
pub async fn get_response(request: &Request, template: &str, filename: &str) -> laravel::Result<Response> {
    boot_core(request).await?;

    let controller = Controller { template };

    let response = match template.to_lowercase().as_str() {
        "original" => controller.get_original(request, filename).await,
        "download" => controller.get_download(request, filename).await,
        "logo" => controller.get_logo(request).await,
        _ => controller.get_image(request, template, filename).await,
    };

    // `catch (NotFoundHttpException) { $this->applyChannelTheme(); throw; }`.
    if response.as_ref().is_err_and(|error| error.status().as_u16() == 404) {
        crate::support::theme::apply_channel_theme();
    }

    response
}

/// `core()` for the image request, which no middleware group loads.
async fn boot_core(request: &Request) -> laravel::Result<()> {
    let url = request.url();

    core::boot(RequestInfo {
        host: request
            .origin()
            .split_once("://")
            .map(|(_, host)| host.to_owned())
            .unwrap_or_default(),
        path: request.path().to_owned(),
        method: request.method().as_str().to_owned(),
        full_url: request.full_url(),
        url,
        ip: request.ip().to_string(),
        ..RequestInfo::default()
    })
    .await?;

    Ok(())
}

struct Controller<'a> {
    /// `$template`: the template segment the url names.
    template: &'a str,
}

impl Controller<'_> {
    /// `getImage($template, $filename)`: an image cut by a template, of the theme its url names or
    /// else the requesting channel's.
    async fn get_image(&self, request: &Request, template: &str, filename: &str) -> laravel::Result<Response> {
        let registry = registry().await?;

        let (name, theme_code) = registry.resolve(template);

        let Some(class) = registry.find(&name, theme_code.as_deref()) else {
            return Err(laravel::abort_with(404, "Template not found."));
        };

        if let Some(role) = product_role(&name, &class) {
            let image = product_image(filename).await?;
            if image.is_some() || filename.starts_with("products/") {
                let mut url = None;
                if let Some(image) = image
                    && let Some(media) = crate::product::media_variants::stored(image.id, filename).await?
                {
                    let sets = crate::product::media_variants::sets(&media, theme_code.as_deref().unwrap_or("default"))
                        .await?;
                    url = sets[role]["src"].as_str().map(str::to_owned);
                }
                let target = match url {
                    Some(url) => url,
                    None => crate::product::helpers::product_image::get_placeholder_url(&name).await?,
                };
                return Ok(Vec::<u8>::new()
                    .with_status(StatusCode::FOUND)
                    .with_header("location", target)
                    .with_header("cache-control", "no-store"));
            }
        }
        let Some(contents) = image_contents(filename).await else {
            return Err(laravel::abort_with(404, "Image not found."));
        };

        let path = prepared_path(filename, &class, &contents);
        let disk = laravel::storage::disk(&laravel::config().filesystems.default)?;
        if !disk.exists(&path).await? {
            return Err(laravel::abort_with(404, "Image variant is not prepared."));
        }
        self.build_response(request, disk.get(&path).await?.to_vec())
    }

    /// `getLogo()`: the Bagisto logo from the update server, remembering a failed fetch for a while.
    async fn get_logo(&self, request: &Request) -> laravel::Result<Response> {
        if laravel::cache::has(LOGO_UNREACHABLE_KEY).await? {
            return Err(laravel::abort_with(404, "Unable to fetch logo."));
        }

        let fetched = async {
            let content = remote_images().await.fetch_from_url(&logo_url().await?).await?;

            self.build_response(request, content)
        };

        match fetched.await {
            Ok(response) => Ok(response),
            Err(_) => {
                laravel::cache::put(LOGO_UNREACHABLE_KEY, true, LOGO_RETRY_MINUTES.minutes()).await?;

                Err(laravel::abort_with(404, "Unable to fetch logo."))
            }
        }
    }

    /// `getOriginal($filename)`: the image without any transformations.
    async fn get_original(&self, request: &Request, filename: &str) -> laravel::Result<Response> {
        let Some(content) = image_contents(filename).await else {
            return Err(laravel::abort_with(404, "Image not found."));
        };

        self.build_response(request, content)
    }

    /// `getDownload($filename)`: the image as a download.
    async fn get_download(&self, request: &Request, filename: &str) -> laravel::Result<Response> {
        let Some(content) = image_contents(filename).await else {
            return Err(laravel::abort_with(404, "Image not found."));
        };

        let response = self.build_response(request, content)?;

        Ok(response.with_header(
            "content-disposition",
            format!("attachment; filename=\"{}\"", php::basename(filename)),
        ))
    }

    /// `buildResponse($content)`: the image response, refusing content that is not a servable
    /// image, answering a matching `If-None-Match` with `304`.
    fn build_response(&self, request: &Request, content: Vec<u8>) -> laravel::Result<Response> {
        let mime = detect_mime(&content);

        if !SERVABLE_MIME_TYPES.contains(&mime.as_str()) {
            return Err(laravel::abort_with(404, "Image not found."));
        }

        let e_tag: String = Md5::digest(&content).iter().map(|byte| format!("{byte:02x}")).collect();

        let not_modified = request.header("if-none-match") == Some(e_tag.as_str());

        let max_age = if self.template == "logo" {
            10080
        } else {
            config::get("imagecache.lifetime")
                .and_then(Value::as_i64)
                .unwrap_or(43200)
        } * 60;

        let length = content.len();

        let (status, body) = if not_modified {
            (StatusCode::NOT_MODIFIED, Vec::new())
        } else {
            (StatusCode::OK, content)
        };

        Ok(body.with_status(status).with_headers([
            ("content-type", mime),
            ("cache-control", format!("max-age={max_age}, public")),
            ("content-length", length.to_string()),
            (
                "content-security-policy",
                "default-src 'none'; style-src 'unsafe-inline'; sandbox".to_owned(),
            ),
            ("etag", e_tag),
            ("x-content-type-options", "nosniff".to_owned()),
        ]))
    }
}

async fn product_image(filename: &str) -> laravel::Result<Option<ProductImage>> {
    ProductImage::query()
        .filter(ProductImage::path.eq(filename))
        .order_by(ProductImage::id)
        .first()
        .await
}

async fn is_product_asset(filename: &str) -> laravel::Result<bool> {
    Ok(filename.starts_with("products/") || product_image(filename).await?.is_some())
}

pub(crate) fn product_role(name: &str, class: &str) -> Option<&'static str> {
    use super::Template;
    use crate::shop::cache_filters::{Large, Medium, Small};
    match (name, class) {
        ("small", Small::CLASS) => Some("thumb"),
        ("medium", Medium::CLASS) => Some("tile"),
        ("large", Large::CLASS) => Some("gallery"),
        _ => None,
    }
}

fn prepared_path(filename: &str, class: &str, contents: &[u8]) -> String {
    use sha2::Sha256;
    let key = Sha256::new()
        .chain_update(b"v1\0")
        .chain_update(filename)
        .chain_update([0])
        .chain_update(super::concrete_class(class))
        .chain_update([0])
        .chain_update(contents)
        .finalize();
    format!("catalog-cache/{}", hex::encode(key))
}

/// Prepare a registered filter outside the request path. Missing sources and unknown
/// templates are errors so an upgrade cannot silently leave behind broken links.
pub async fn prepare_template(filename: &str, name: &str, theme: Option<&str>) -> laravel::Result<()> {
    let class = registry()
        .await?
        .find(name, theme)
        .ok_or_else(|| laravel::Error::msg("Unknown image template"))?;
    if product_role(name, &class).is_some() && is_product_asset(filename).await? {
        return Ok(());
    }
    let contents = image_contents(filename)
        .await
        .ok_or_else(|| laravel::Error::msg(format!("Missing image {filename}")))?;
    let disk = laravel::storage::disk(&laravel::config().filesystems.default)?;
    render_to_disk(filename, name, theme, &class, &contents, &disk).await
}

async fn render_to_disk(
    filename: &str,
    name: &str,
    theme: Option<&str>,
    class: &str,
    contents: &[u8],
    disk: &laravel::storage::Disk,
) -> laravel::Result<()> {
    let path = prepared_path(filename, class, contents);
    if disk.exists(&path).await? {
        return Ok(());
    }
    match crate::shop::cache_filters::SOURCE
        .scope(format!("/{filename}"), apply_template(class, contents))
        .await
    {
        Ok(bytes) => disk.put(&path, bytes).await,
        Err(error) => {
            let message = format!("Could not prepare {name} for {filename}: {error}");
            report_unprocessable(name, theme, filename, contents, error);
            Err(laravel::Error::msg(message))
        }
    }
}

pub async fn prepare(filename: &str) -> laravel::Result<()> {
    let disk = laravel::storage::disk(&laravel::config().filesystems.default)?;
    let bytes = disk.get(filename).await?;
    prepare_bytes(filename, &bytes, &disk).await
}

pub(crate) async fn prepare_renamed(source: &str, target: &str) -> laravel::Result<()> {
    let disk = laravel::storage::disk(&laravel::config().filesystems.default)?;
    let bytes = disk.get(source).await?;
    // Legacy files can be renamed even when their format has no image filter.
    if PROCESSABLE_MIME_TYPES.contains(&detect_mime(&bytes).as_str()) {
        prepare_variants(target, &bytes, &disk, is_product_asset(source).await?).await?;
    }
    Ok(())
}

pub(crate) async fn prepare_bytes(
    filename: &str,
    contents: &[u8],
    disk: &laravel::storage::Disk,
) -> laravel::Result<()> {
    prepare_variants(filename, contents, disk, is_product_asset(filename).await?).await
}

async fn prepare_variants(
    filename: &str,
    contents: &[u8],
    disk: &laravel::storage::Disk,
    product_asset: bool,
) -> laravel::Result<()> {
    let registry = registry().await?;
    let mut themes = vec![None];
    if let Some(shop) = config::get("themes.shop").and_then(Value::as_object) {
        themes.extend(shop.keys().map(|name| Some(name.as_str())));
    }
    let mut seen = std::collections::BTreeSet::new();
    for theme in themes {
        for (name, class) in registry.all(theme) {
            if product_asset && product_role(&name, &class).is_some() {
                continue;
            }
            if seen.insert(class.clone()) {
                render_to_disk(filename, &name, theme, &class, contents, disk).await?;
            }
        }
    }
    Ok(())
}

#[laravel::console::command("media:prepare-assets")]
async fn prepare_assets(console: &mut laravel::console::Console) -> laravel::Result<()> {
    use futures_util::TryStreamExt;
    let mut count = 0;
    for dir in ["categories", "themes", "attribute-options"] {
        if !laravel::storage::directory_exists(dir).await? {
            continue;
        }
        let mut files = laravel::storage::all_files(dir)?;
        while let Some(file) = files.try_next().await? {
            if matches!(
                file.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(),
                "webp" | "jpeg" | "jpg" | "png" | "gif" | "bmp" | "avif"
            ) {
                prepare(&file).await?;
                count += 1;
            }
        }
    }
    console.info(format!("Checked {count} storefront assets"));
    Ok(())
}

/// `applyTemplate($class, $contents)`: the stored image run through the filter the container
/// builds for a template class, as the bytes of the image it produces.
async fn apply_template(class: &str, contents: &[u8]) -> laravel::Result<Vec<u8>> {
    let filter = super::make(class).await?;

    filter.apply_filter(Image::from_bytes(contents)?)?.to_bytes()
}

/// `reportUnprocessable(...)`: reports a stored image of a type the driver processes that still
/// failed, leaving any other file and a filter's deliberate HTTP response unreported. An HTTP
/// response is an error that answers with a status of its own rather than as a server failure.
fn report_unprocessable(
    template: &str,
    theme_code: Option<&str>,
    filename: &str,
    contents: &[u8],
    exception: laravel::Error,
) {
    if !exception.status().is_server_error() {
        return;
    }

    let mime = detect_mime(contents);

    if !PROCESSABLE_MIME_TYPES.contains(&mime.as_str()) {
        return;
    }

    report_throttled(UnprocessableImage::new(
        template, filename, theme_code, &mime, exception,
    ));
}

/// `getImageContents($filename)`: the image from the configured disk, then from the configured
/// paths, for a file published beside the application rather than held on a disk.
async fn image_contents(filename: &str) -> Option<Vec<u8>> {
    if let Some(contents) = read_from_disk(&sanitize_filename(filename)).await {
        return Some(contents);
    }

    let path = image_path(filename);

    if !path.is_file() {
        return None;
    }

    tokio::fs::read(path).await.ok()
}

/// `readFromDisk($path)`: the file through the default disk's driver, or `None` for a file it
/// cannot read.
async fn read_from_disk(path: &str) -> Option<Vec<u8>> {
    let disk = image_disk().await;

    match disk.read(path).await {
        Ok(contents) => Some(contents),
        Err(FilesystemOperationFailed::PathTraversalDetected { .. }) => None,
        Err(exception) => {
            report_unreadable(disk.as_ref(), path, exception).await;

            None
        }
    }
}

/// `reportUnreadable(...)`: reports a failed read unless the disk says the file is simply not
/// there, and reports the disk itself when it cannot say.
async fn report_unreadable(disk: &dyn ImageDisk, path: &str, exception: FilesystemOperationFailed) {
    let failure = match disk.file_exists(path).await {
        Ok(true) => Some(exception),
        Ok(false) => None,
        Err(check_failure) => Some(check_failure),
    };

    if let Some(failure) = failure {
        let default_disk = laravel::config().filesystems.default.clone();

        report_throttled(UnreadableImage::new(&default_disk, path, failure));
    }
}

/// `getImagePath($filename)`: the file under the first configured path holding it, then under the
/// public storage, the public directory and its storage link, else where the public storage would
/// hold it.
fn image_path(filename: &str) -> PathBuf {
    let filename = sanitize_filename(filename);
    let app = &laravel::config().app;

    let configured: Vec<PathBuf> = match config::get("imagecache.paths") {
        Some(Value::Array(paths)) => paths.iter().filter_map(Value::as_str).map(PathBuf::from).collect(),
        Some(Value::Object(paths)) => paths.values().filter_map(Value::as_str).map(PathBuf::from).collect(),
        _ => Vec::new(),
    };

    let bases = configured
        .into_iter()
        .map(|base| {
            if base.is_relative() {
                app.base_path.join(base)
            } else {
                base
            }
        })
        .chain([
            app.storage_path("app/public"),
            app.public_path(""),
            app.public_path("storage"),
        ]);

    for base in bases {
        if let Some(path) = contained(&base, &filename) {
            return path;
        }
    }

    app.storage_path(format!("app/public/{filename}"))
}

/// `realpath($base.'/'.$filename)` when it lies inside `realpath($base)`.
fn contained(base: &Path, filename: &str) -> Option<PathBuf> {
    let base = std::fs::canonicalize(base).ok()?;
    let path = std::fs::canonicalize(base.join(filename)).ok()?;

    (path.starts_with(&base) && path != base).then_some(path)
}

/// `sanitizeFilename($filename)`: the filename without parent traversals or leading slashes.
fn sanitize_filename(filename: &str) -> String {
    let mut filename = filename.to_owned();

    loop {
        let sanitized = ["../", "..\\", "/..", "\\.."]
            .iter()
            .fold(filename.clone(), |sanitized, traversal| {
                sanitized.replace(traversal, "")
            });

        if sanitized == filename {
            break;
        }

        filename = sanitized;
    }

    filename.trim_start_matches(['/', '\\']).to_owned()
}

/// `detectMime($content)`: the media type the bytes read as, whatever the file is named.
fn detect_mime(content: &[u8]) -> String {
    sanitizer::mime_type(content)
}

/// The disk the image cache reads, as the application binds it.
async fn image_disk() -> Arc<dyn ImageDisk> {
    match laravel::resolve::<dyn ImageDisk>().await {
        Ok(disk) => Arc::from(disk),
        Err(_) => Arc::new(DefaultDisk),
    }
}

/// Where the logo is fetched from, as the application binds it.
async fn remote_images() -> Arc<dyn RemoteImages> {
    match laravel::resolve::<dyn RemoteImages>().await {
        Ok(remote) => Arc::from(remote),
        Err(_) => Arc::new(HttpRemoteImages),
    }
}

/// `getLogoUrl()`: the logo url, naming the packages this installation runs.
async fn logo_url() -> laravel::Result<String> {
    let packages = installed_packages().await;

    if packages.is_empty() {
        return Ok(BAGISTO_LOGO.to_owned());
    }

    let separator = if BAGISTO_LOGO.contains('?') { '&' } else { '?' };
    let query = php::http_build_query(&Map::from_iter([("modules".to_owned(), json!(packages))]));

    Ok(format!("{BAGISTO_LOGO}{separator}{query}"))
}

/// `InstalledPackages::all()`: the identifier of every package under `packages/Webkul`, its
/// composer name or else its directory name, sorted.
async fn installed_packages() -> Vec<String> {
    let path = laravel::config().app.base_path.join(PACKAGES_PATH);

    let Ok(mut entries) = tokio::fs::read_dir(&path).await else {
        return Vec::new();
    };

    let mut packages = Vec::new();

    while let Ok(Some(entry)) = entries.next_entry().await {
        let directory = entry.file_name().to_string_lossy().into_owned();

        if directory.starts_with('.') || !entry.path().is_dir() {
            continue;
        }

        let name = tokio::fs::read_to_string(entry.path().join("composer.json"))
            .await
            .ok()
            .and_then(|manifest| serde_json::from_str::<Value>(&manifest).ok())
            .and_then(|manifest| manifest["name"].as_str().map(|name| name.trim().to_owned()))
            .filter(|name| !name.is_empty());

        packages.push(name.unwrap_or(directory));
    }

    packages.sort();

    packages
}

/// The logo fetched over HTTP, as `fetchFromUrl` does with `file_get_contents`.
pub struct HttpRemoteImages;

impl RemoteImages for HttpRemoteImages {
    fn fetch_from_url<'a>(&'a self, url: &'a str) -> BoxFuture<'a, laravel::Result<Vec<u8>>> {
        Box::pin(async move {
            let mut headers = vec![
                ("Accept-language".to_owned(), "en".to_owned()),
                ("Domain".to_owned(), laravel::config().app.url.clone()),
            ];
            headers.extend(admin_headers().await?);
            headers.push((
                "User-Agent".to_owned(),
                "Mozilla/5.0 (Windows NT 6.1) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/97.0.4692.71 Safari/537.36"
                    .to_owned(),
            ));

            let response = client::get(url)
                .headers(headers)
                .timeout(FETCH_TIMEOUT.seconds())
                .await
                .and_then(client::Response::ensure_successful)
                .map_err(|_| laravel::Error::msg(format!("Unable to fetch from URL: {url}")))?;

            Ok(response.bytes().to_vec())
        })
    }
}

/// `getAdminHeaders()`: the installer's admin, the lowest id, url encoded.
async fn admin_headers() -> laravel::Result<Vec<(String, String)>> {
    let Some(admin) = Admin::query().order_by(Admin::id).first().await? else {
        return Ok(Vec::new());
    };

    Ok(vec![
        ("Admin-Name".to_owned(), php::rawurlencode(&admin.name)),
        ("Admin-Email".to_owned(), php::rawurlencode(&admin.email)),
    ])
}
