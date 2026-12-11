//! The PHP built-ins and Laravel test helpers the image cache tests use: fake uploaded images,
//! `getimagesizefromstring`, `rawurlencode`, array identity, and the storage directories the tests
//! share.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use laravel::axum::body::{Body, to_bytes};
use laravel::axum::extract::ConnectInfo;
use laravel::axum::http::{HeaderMap, Request, StatusCode};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::Value;

/// `UploadedFile::fake()->image($name, $width, $height)->getContent()`: a PNG, or a GIF for a name
/// ending in `.gif`, of the size.
pub async fn fake_image(name: &str, width: u16, height: u16) -> laravel::Result<Vec<u8>> {
    if name.to_ascii_lowercase().ends_with(".gif") {
        return Ok(gif(width, height));
    }

    let png = Attachment::fake_image(name, width.into(), height.into())
        .read(Path::new("."))
        .await
        .map_err(laravel::Error::from)?;

    Ok(png.to_vec())
}

/// A GIF of one colour: its header, a two-colour table and one image of LZW codes, each pixel a
/// clear code followed by colour 0, so the code size never grows.
fn gif(width: u16, height: u16) -> Vec<u8> {
    const CLEAR: u16 = 4;
    const END: u16 = 5;

    let mut bytes = b"GIF89a".to_vec();
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    bytes.extend([0x80, 0, 0]);
    bytes.extend([0, 0, 0, 0xff, 0xff, 0xff]);
    bytes.push(0x2c);
    bytes.extend([0, 0, 0, 0]);
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    bytes.push(0);
    bytes.push(2);

    let pixels = usize::from(width) * usize::from(height);
    let codes = (0..pixels).flat_map(|_| [CLEAR, 0]).chain([END]);

    let mut data = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for code in codes {
        buffer |= u32::from(code) << bits;
        bits += 3;
        while bits >= 8 {
            data.push((buffer & 0xff) as u8);
            buffer >>= 8;
            bits -= 8;
        }
    }
    if bits > 0 {
        data.push((buffer & 0xff) as u8);
    }

    for block in data.chunks(255) {
        bytes.push(block.len() as u8);
        bytes.extend(block);
    }
    bytes.push(0);
    bytes.push(0x3b);

    bytes
}

/// `getimagesizefromstring($contents)`'s width and height of a PNG, GIF or JPEG, or `None` where
/// PHP answers `false`.
pub fn image_size(contents: &[u8]) -> Option<[u32; 2]> {
    let be32 = |at: usize| Some(u32::from_be_bytes(contents.get(at..at + 4)?.try_into().ok()?));
    let le16 = |at: usize| {
        Some(u32::from(u16::from_le_bytes(
            contents.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let be16 = |at: usize| {
        Some(u32::from(u16::from_be_bytes(
            contents.get(at..at + 2)?.try_into().ok()?,
        )))
    };

    if contents.starts_with(b"\x89PNG\r\n\x1a\n") && contents.get(12..16) == Some(b"IHDR") {
        return Some([be32(16)?, be32(20)?]);
    }

    if contents.starts_with(b"GIF87a") || contents.starts_with(b"GIF89a") {
        return Some([le16(6)?, le16(8)?]);
    }

    if contents.starts_with(&[0xff, 0xd8]) {
        let mut at = 2;
        while at + 4 <= contents.len() {
            if contents[at] != 0xff {
                return None;
            }
            let marker = contents[at + 1];
            let length = usize::try_from(be16(at + 2)?).ok()?;
            if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
                return Some([be16(at + 7)?, be16(at + 5)?]);
            }
            at += 2 + length;
        }
    }

    None
}

/// A response with its body as the bytes the application sent: `TestResponse` hands its body out
/// only as text, with bytes that are not UTF-8 replaced by `U+FFFD`, which an image never survives.
pub struct ImageResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl ImageResponse {
    /// `$response->getContent()`.
    pub fn content(&self) -> &[u8] {
        &self.body
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    #[track_caller]
    pub fn assert_status(&self, expected: u16) -> &Self {
        assert_eq!(
            self.status.as_u16(),
            expected,
            "expected status {expected}, got {}: {}",
            self.status,
            String::from_utf8_lossy(&self.body)
        );
        self
    }

    #[track_caller]
    pub fn assert_ok(&self) -> &Self {
        self.assert_status(200)
    }

    #[track_caller]
    pub fn assert_not_found(&self) -> &Self {
        self.assert_status(404)
    }
}

/// `$this->get($url, $headers)` for an image: the request goes through the application's router,
/// as the test client sends it, and the response's body is read as bytes.
pub async fn get_image(app: &Application, url: &str, headers: &[(&str, &str)]) -> ImageResponse {
    use tower::ServiceExt;

    app.boot().await.expect("the application boots");

    let host = url
        .split_once("://")
        .map_or("localhost", |(_, rest)| rest.split('/').next().unwrap_or(rest));

    // The headers the test client sends with every request.
    let mut request = Request::get(url)
        .header("host", host)
        .header("sec-fetch-site", "same-origin");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut request = request.body(Body::empty()).expect("a valid image request");
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)));

    let response = app
        .clone()
        .into_router()
        .oneshot(request)
        .await
        .unwrap_or_else(|never| match never {});
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.expect("the image body reads in full");

    ImageResponse {
        status: parts.status,
        headers: parts.headers,
        body: body.to_vec(),
    }
}

/// `rawurlencode($text)`: every byte but letters, digits and `-_.~` percent-encoded.
pub fn rawurlencode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// An array's key and value pairs in order, as PHP's `===` compares arrays, or `None` for a value
/// that is not an array.
pub fn pairs(array: &Value) -> Option<Vec<(&str, &Value)>> {
    Some(
        array
            .as_object()?
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect(),
    )
}

/// `array_keys($array)`, or `None` for a value that is not an array.
pub fn keys(array: &Value) -> Option<Vec<&str>> {
    Some(array.as_object()?.keys().map(String::as_str).collect())
}

/// `toHaveKey($key)`: the value is an array holding the key, whatever its value.
pub fn has_key(array: &Value, key: &str) -> bool {
    array.as_object().is_some_and(|array| array.contains_key(key))
}

/// `url($path)`.
pub fn url(path: &str) -> String {
    laravel::url::to(path)
}

static DIRECTORY_TURNS: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Mutex::default);

/// A directory under `storage_path()` the tests of a file share, held for one test at a time: PHP
/// runs those tests one after another and deletes the directory after each (`afterEach`), while
/// Rust runs them at once. Dropping it deletes the directory and lets the next test have it.
pub struct StorageDirectory {
    path: PathBuf,
    _turn: tokio::sync::OwnedMutexGuard<()>,
}

impl StorageDirectory {
    /// Waits for the directory's turn, without creating it.
    pub async fn claim(app: &Application, relative: &str) -> Self {
        let path = app.config().app.storage_path(relative);
        let turn = Arc::clone(
            DIRECTORY_TURNS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(path.clone())
                .or_default(),
        );

        Self {
            path,
            _turn: turn.lock_owned().await,
        }
    }

    /// Waits for the directory's turn, then `File::ensureDirectoryExists(storage_path($relative))`.
    pub async fn ensure(app: &Application, relative: &str) -> laravel::Result<Self> {
        let directory = Self::claim(app, relative).await;
        tokio::fs::create_dir_all(&directory.path).await?;

        Ok(directory)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A path inside the directory.
    pub fn join(&self, path: impl AsRef<Path>) -> PathBuf {
        self.path.join(path)
    }
}

impl Drop for StorageDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
