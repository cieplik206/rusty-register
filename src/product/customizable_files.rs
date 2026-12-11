//! The files a customer uploads for a product's `file` customizable options:
//! `AbstractType::isCustomizableFileAllowed` and `storeCustomizableFile`.
//!
//! PHP finds the `UploadedFile` inside `request()->all()`. Request input here is JSON, so the
//! handler that adds to the cart hands the uploads to the product type through [`scope`], keyed
//! by option id, and leaves the PHP-serialised `{}` in the input where the file was.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::Path;

use laravel::http::UploadedFile;

/// `AbstractType::MAX_CUSTOMIZABLE_FILE_SIZE`.
pub const MAX_CUSTOMIZABLE_FILE_SIZE: u64 = 10_485_760;

/// `AbstractType::BLOCKED_UPLOAD_EXTENSIONS`.
pub const BLOCKED_UPLOAD_EXTENSIONS: [&str; 42] = [
    "asp", "aspx", "cgi", "hta", "htaccess", "htm", "html", "js", "jsp", "mht", "mhtml", "mjs", "pgif", "phar", "php",
    "php2", "php3", "php4", "php5", "php6", "php7", "php8", "phps", "pht", "phtm", "phtml", "pl", "py", "rdf", "sh",
    "shtm", "shtml", "stm", "svg", "svgz", "swf", "xht", "xhtml", "xml", "xsl", "xslt", "xul",
];

/// `AbstractType::BLOCKED_UPLOAD_MIME_TYPES`.
pub const BLOCKED_UPLOAD_MIME_TYPES: [&str; 19] = [
    "application/ecmascript",
    "application/javascript",
    "application/rdf+xml",
    "application/vnd.adobe.flash.movie",
    "application/vnd.mozilla.xul+xml",
    "application/x-httpd-php",
    "application/x-php",
    "application/x-shockwave-flash",
    "application/xhtml+xml",
    "application/xml",
    "application/xslt+xml",
    "image/svg",
    "image/svg+xml",
    "text/ecmascript",
    "text/html",
    "text/javascript",
    "text/x-php",
    "text/xml",
    "text/xsl",
];

/// The uploads of the request, by the id of the option they were posted for.
pub type Uploads = BTreeMap<u32, UploadedFile>;

tokio::task_local! {
    static UPLOADS: Uploads;
}

/// Runs `future` with the request's uploads available to the product types.
pub fn scope<F: Future>(uploads: Uploads, future: F) -> impl Future<Output = F::Output> {
    UPLOADS.scope(uploads, future)
}

/// The upload posted for the option, when the request carried one.
pub fn uploaded(option_id: u32) -> Option<UploadedFile> {
    UPLOADS
        .try_with(|uploads| uploads.get(&option_id).cloned())
        .ok()
        .flatten()
}

/// `$file->getClientOriginalExtension()`, lowercased.
fn client_extension(file: &UploadedFile) -> String {
    Path::new(file.client_name())
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

/// `$file->getMimeType()`: the type fileinfo reads from the contents, including the markup it
/// recognises as a page (HTML, XML, SVG, PHP).
fn mime_type(contents: &[u8]) -> String {
    if let Some(kind) = infer::get(contents) {
        return kind.mime_type().to_owned();
    }

    let Ok(text) = std::str::from_utf8(contents) else {
        return "application/octet-stream".to_owned();
    };

    let start = text.trim_start_matches('\u{feff}').trim_start().to_lowercase();

    if start.starts_with("<?php") {
        return "text/x-php".to_owned();
    }

    if start.starts_with("<svg") || (start.starts_with("<?xml") && start.contains("<svg")) {
        return "image/svg+xml".to_owned();
    }

    if start.starts_with("<?xml") {
        return "text/xml".to_owned();
    }

    const HTML_STARTS: [&str; 16] = [
        "<!doctype html",
        "<html",
        "<head",
        "<body",
        "<title",
        "<script",
        "<style",
        "<iframe",
        "<table",
        "<div",
        "<h1",
        "<a ",
        "<font",
        "<br",
        "<p>",
        "<!--",
    ];

    if HTML_STARTS.iter().any(|tag| start.starts_with(tag)) {
        return "text/html".to_owned();
    }

    if text.is_empty() {
        "application/x-empty".to_owned()
    } else {
        "text/plain".to_owned()
    }
}

/// Port of `AbstractType::isCustomizableFileAllowed`: the upload's extension is one the option
/// accepts, and neither it nor the file's contents would be served as a page.
pub async fn is_allowed(file: &UploadedFile, supported_extensions: &[String]) -> laravel::Result<bool> {
    let extension = client_extension(file);

    let well_formed = (1..=10).contains(&extension.len())
        && extension
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit());

    if !well_formed
        || BLOCKED_UPLOAD_EXTENSIONS.contains(&extension.as_str())
        || BLOCKED_UPLOAD_MIME_TYPES.contains(&mime_type(&file.bytes().await?).as_str())
        || file.size() > MAX_CUSTOMIZABLE_FILE_SIZE
    {
        return Ok(false);
    }

    Ok(supported_extensions.is_empty()
        || supported_extensions
            .iter()
            .any(|supported| supported.to_lowercase().trim_start_matches('.') == extension))
}

/// Port of `AbstractType::storeCustomizableFile`: the upload kept in the cart's directory under a
/// random name and its own extension.
pub async fn store(file: &UploadedFile, cart_id: u32) -> laravel::Result<String> {
    file.store_as(
        format!("carts/{cart_id}"),
        format!("{}.{}", laravel::str::random(40), client_extension(file)),
    )
    .await
}
