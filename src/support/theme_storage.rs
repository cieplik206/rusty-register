//! Port of `Webkul\Theme\ThemeStorage` (`bagisto_theme_storage()`): resolves the media paths theme
//! customizations record to the URLs they are served from, on whichever disk the store uses.

use std::ops::Range;
use std::sync::LazyLock;

use laravel::config::filesystems::DiskConfig;
use regex::Regex;

use crate::image_cache;
use crate::support::core::site_url;
use crate::support::storage::{default_disk_url, is_default_disk_local};

/// `ThemeStorage::SIZES`: the image cache sizes a stored image is offered in.
pub const SIZES: [&str; 3] = ["large", "medium", "small"];

/// `ThemeStorage::MEDIA_REFERENCE`: what authored markup writes before a stored path instead of
/// a URL, so the markup survives a change of domain, directory or disk.
pub const MEDIA_REFERENCE: &str = "__media__/";

/// `imageUrls()`: a stored image's URL and its resized URLs, keyed by size in [`SIZES`] order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageUrls {
    pub url: Option<String>,
    pub srcset: Vec<(String, Option<String>)>,
}

/// `url($path)`: the URL a stored path is served from on the default disk, or the path itself
/// when it is already absolute, or `None` when no path was recorded.
pub async fn url(path: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(path) = normalize(path) else {
        return Ok(None);
    };

    if is_absolute(&path) {
        return Ok(Some(path));
    }

    if !is_driver_local() {
        return Ok(Some(default_disk_url(&path).await?));
    }

    Ok(Some(site_url(&path_on_site(&path).await?)))
}

/// `resizedUrl($path, $size)`: the image cache URL of a stored image at `size` (naming the pinned
/// theme, if any), falling back to [`url`] when the image cache route is off.
pub async fn resized_url(path: Option<&str>, size: &str) -> laravel::Result<Option<String>> {
    let Some(path) = normalize(path) else {
        return Ok(None);
    };

    if is_absolute(&path) {
        return Ok(Some(path));
    }

    match image_cache::image_url(&path, size).await? {
        Some(url) => Ok(Some(url)),
        None => url(Some(&path)).await,
    }
}

/// `imageUrls($path)`: a stored image's URL alongside its URL at every size.
pub async fn image_urls(path: Option<&str>) -> laravel::Result<Option<ImageUrls>> {
    let Some(path) = normalize(path) else {
        return Ok(None);
    };

    let mut srcset = Vec::with_capacity(SIZES.len());
    for size in SIZES {
        srcset.push((size.to_owned(), resized_url(Some(&path), size).await?));
    }

    Ok(Some(ImageUrls {
        url: url(Some(&path)).await?,
        srcset,
    }))
}

/// [`image_urls`] for the views, which render synchronously: the default disk's URL comes from
/// its configured public URL (a local disk's from the `/storage` mount), and the resized URLs
/// from the package's image cache templates.
pub fn image_urls_now(path: Option<&str>) -> laravel::Result<Option<ImageUrls>> {
    let Some(path) = normalize(path) else {
        return Ok(None);
    };

    let url = url_now(&path)?;

    let srcset = SIZES
        .iter()
        .map(|size| {
            let resized = if is_absolute(&path) {
                Some(path.clone())
            } else {
                image_cache::url(&path, size).or_else(|| Some(url.clone()))
            };

            ((*size).to_owned(), resized)
        })
        .collect();

    Ok(Some(ImageUrls { url: Some(url), srcset }))
}

/// [`url`] of a normalized path, synchronously.
fn url_now(path: &str) -> laravel::Result<String> {
    if is_absolute(path) {
        return Ok(path.to_owned());
    }

    if let Some(url) = crate::support::storage::remote_disk_url(path) {
        return Ok(url);
    }

    let config = laravel::config();
    let filesystems = &config.filesystems;

    let public_url = match filesystems.disks.get(&filesystems.default) {
        Some(DiskConfig::Local(_)) => return Ok(crate::support::storage::url(path)),
        Some(DiskConfig::LaravelCloud(disk)) => disk.public_url.clone(),
        Some(DiskConfig::S3(disk)) => disk.public_url.clone(),
        _ => None,
    };

    let base = public_url.ok_or_else(|| laravel::Error::msg("The default disk has no public URL."))?;

    let encoded: Vec<String> = path.split('/').map(crate::support::php::rawurlencode).collect();

    Ok(format!("{}/{}", base.trim_end_matches('/'), encoded.join("/")))
}

/// `embedUrl($path)`: the URL written into authored markup: domain free on a local disk, the
/// disk's full URL on a remote one.
pub async fn embed_url(path: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(path) = normalize(path) else {
        return Ok(None);
    };

    if is_absolute(&path) || !is_driver_local() {
        return url(Some(&path)).await;
    }

    let resolved = url(Some(&path)).await?.unwrap_or_default();

    match url_path(&resolved).filter(|path| !path.is_empty()) {
        Some(site_path) => Ok(Some(site_path.to_owned())),
        None => Ok(Some(format!("/{}", path_on_site(&path).await?))),
    }
}

/// `mediaReference($path)`: the [`MEDIA_REFERENCE`] authored markup records for a stored path.
pub fn media_reference(path: Option<&str>) -> Option<String> {
    let path = normalize(path)?;

    if is_absolute(&path) {
        return Some(path);
    }

    Some(format!("{MEDIA_REFERENCE}{path}"))
}

/// `resolveMarkup($markup)`: authored markup with every media reference, and every storage URL
/// written before markup kept references, resolved to the URL it is served from.
pub async fn resolve_markup(markup: Option<&str>) -> laravel::Result<String> {
    let markup = markup.unwrap_or_default();
    let references = media_references(markup);

    let mut urls = Vec::with_capacity(references.len());
    for (_, path) in &references {
        urls.push(embed_url(Some(path)).await?.unwrap_or_default());
    }

    Ok(splice(markup, &references, urls))
}

/// [`resolve_markup`] for the views, which render synchronously: URLs are built as
/// [`image_urls_now`] builds them.
pub fn resolve_markup_now(markup: Option<&str>) -> laravel::Result<String> {
    let markup = markup.unwrap_or_default();
    let references = media_references(markup);

    let urls = references
        .iter()
        .map(|(_, path)| embed_url_now(path))
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(splice(markup, &references, urls))
}

/// The byte ranges of the media references in `markup`, with the stored path each names.
fn media_references(markup: &str) -> Vec<(Range<usize>, String)> {
    static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r#"(?:{}|/storage/|storage/)([^\s'"()<>]+)"#,
            regex::escape(MEDIA_REFERENCE)
        ))
        .expect("the reference pattern compiles")
    });

    let mut references = Vec::new();
    let mut from = 0;

    while let Some(found) = REFERENCE.captures_at(markup, from) {
        let whole = found.get(0).expect("a match has its whole text");

        if !follows_a_boundary(markup, whole.start()) {
            from = next_char(markup, whole.start());
            continue;
        }

        references.push((whole.range(), found[1].to_owned()));
        from = whole.end();
    }

    references
}

/// `markup` with each reference's range replaced by its URL.
fn splice(markup: &str, references: &[(Range<usize>, String)], urls: Vec<String>) -> String {
    let mut resolved = String::with_capacity(markup.len());
    let mut copied = 0;

    for ((range, _), url) in references.iter().zip(urls) {
        resolved.push_str(&markup[copied..range.start]);
        resolved.push_str(&url);
        copied = range.end;
    }

    resolved.push_str(&markup[copied..]);

    resolved
}

/// [`embed_url`], synchronously.
fn embed_url_now(path: &str) -> laravel::Result<String> {
    let Some(path) = normalize(Some(path)) else {
        return Ok(String::new());
    };

    let resolved = url_now(&path)?;

    if is_absolute(&path) || !is_driver_local() {
        return Ok(resolved);
    }

    Ok(match url_path(&resolved).filter(|site_path| !site_path.is_empty()) {
        Some(site_path) => site_path.to_owned(),
        None => format!("/storage/{path}"),
    })
}

/// `base()`: the URL stored media are served under, which the theme editor is given.
pub async fn base() -> laravel::Result<String> {
    const SENTINEL: &str = "__base__";

    let url = url(Some(SENTINEL)).await?.unwrap_or_default();

    Ok(match url.strip_suffix(SENTINEL) {
        Some(base) => base.to_owned(),
        None => url,
    })
}

/// `normalize($path)`: the path a recorded value names on the disk, without a leading slash or
/// the legacy `storage/` prefix; an absolute URL as it is, and `None` for a blank value.
pub fn normalize(path: Option<&str>) -> Option<String> {
    let path = path
        .unwrap_or_default()
        .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);

    if path.is_empty() {
        return None;
    }

    if is_absolute(path) {
        return Some(path.to_owned());
    }

    let path = path.trim_start_matches('/');

    Some(path.strip_prefix("storage/").unwrap_or(path).to_owned())
}

/// `pathOnSite($path)`: where a stored path is served from, relative to the directory the
/// application is served from, which the disk's URL already carries.
async fn path_on_site(path: &str) -> laravel::Result<String> {
    Ok(published_path(&default_disk_url(path).await?, path))
}

/// [`path_on_site`] of the disk's URL for the path.
fn published_path(storage_url: &str, path: &str) -> String {
    let Some(published) = url_path(storage_url).filter(|published| !published.is_empty()) else {
        return format!("storage/{path}");
    };

    let config = laravel::config();
    let base = url_path(&config.app.url).unwrap_or_default().trim_end_matches('/');

    let published = match published.strip_prefix(base) {
        Some(rest) if !base.is_empty() && rest.starts_with('/') => rest,
        _ => published,
    };

    published.trim_start_matches('/').to_owned()
}

/// `isAbsolute($path)`.
fn is_absolute(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://") || path.starts_with("//")
}

/// `isDriverLocal()`: whether the default disk is served from the local filesystem.
fn is_driver_local() -> bool {
    is_default_disk_local()
}

/// `parse_url($url, PHP_URL_PATH)`.
fn url_path(url: &str) -> Option<&str> {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest,
        None => match url.strip_prefix("//") {
            Some(rest) => rest,
            None => return Some(url.split(['?', '#']).next().unwrap_or_default()),
        },
    };

    let path = &rest[rest.find('/')?..];

    Some(path.split(['?', '#']).next().unwrap_or_default())
}

/// The pattern's `(?:(?<=['"(\s])|^)`: a reference starts the markup or follows a quote, a
/// parenthesis or white space.
fn follows_a_boundary(markup: &str, start: usize) -> bool {
    markup[..start]
        .chars()
        .next_back()
        .is_none_or(|previous| matches!(previous, '\'' | '"' | '(') || previous.is_whitespace())
}

fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(text.len(), |c| at + c.len_utf8())
}
