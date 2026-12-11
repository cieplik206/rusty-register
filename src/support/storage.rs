//! The `Storage` facade's default disk as Bagisto reads it, with the stand-in for what the PHP tests
//! do by mocking `Storage`.

use std::path::{Component, Path};
use std::sync::{Arc, PoisonError, RwLock};

use laravel::config::filesystems::DiskConfig;

type UrlBuilder = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// The default disk the application's tests swapped for one that is not local. Registered in the
/// application's configuration, so each test's application keeps its own.
#[derive(Default)]
pub struct RemoteDisk {
    url: RwLock<Option<UrlBuilder>>,
}

fn remote_url() -> Option<UrlBuilder> {
    laravel::context::Context::current()?;

    let config = laravel::config();
    let remote = config.get::<RemoteDisk>()?;

    remote.url.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// `Storage::shouldReceive('getAdapter')->andReturn(Mockery::mock(FilesystemAdapter::class))`, with
/// `url` answered by `url`, `exists` answering true and deletes doing nothing: the default disk
/// becomes one that is not local, for the rest of the test's application.
///
/// The framework's disks cannot be replaced once the application booted, so only what Bagisto
/// asks the facade itself is answered here: whether the disk is local ([`is_default_disk_local`])
/// and its URLs ([`url`], [`default_disk_url`]). Files are still read, checked and deleted on the
/// configured (in tests, faked) disk.
///
/// # Panics
///
/// Panics outside an application.
pub fn fake_remote_default_disk(url: impl Fn(&str) -> String + Send + Sync + 'static) {
    let config = laravel::config();
    let remote = config
        .get::<RemoteDisk>()
        .expect("the application registers the remote disk stand-in");

    *remote.url.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(url));
}

/// `Storage::getAdapter() instanceof LocalFilesystemAdapter`: whether the default disk is served
/// from the local filesystem.
pub fn is_default_disk_local() -> bool {
    if remote_url().is_some() {
        return false;
    }

    let config = laravel::config();
    let filesystems = &config.filesystems;

    matches!(filesystems.disks.get(&filesystems.default), Some(DiskConfig::Local(_)))
}

/// The URL of `path` on the remote default disk [`fake_remote_default_disk`] put in place, if any.
pub fn remote_disk_url(path: &str) -> Option<String> {
    remote_url().map(|url| url(path))
}

/// `Storage::url($path)` on the default disk, as that disk builds it.
pub async fn default_disk_url(path: &str) -> laravel::Result<String> {
    match remote_url() {
        Some(url) => Ok(url(path)),
        None => laravel::storage::default_disk()?.url(path).await,
    }
}

/// `Storage::url($path)` on the default, public disk: the path under the app's `/storage` mount.
pub fn url(path: &str) -> String {
    if let Some(url) = remote_url() {
        return url(path);
    }

    format!(
        "{}/storage/{}",
        laravel::config().app.url.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// `Storage::get($path)` on the default disk for the views, which render synchronously: a local
/// disk's file read from its root, `None` when it is missing. Files on other disks can't be read
/// without awaiting, so they read as missing.
pub fn get_now(path: &str) -> Option<Vec<u8>> {
    let config = laravel::config();
    let filesystems = &config.filesystems;

    let Some(DiskConfig::Local(disk)) = filesystems.disks.get(&filesystems.default) else {
        return None;
    };

    let path = Path::new(path);
    if !path
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return None;
    }

    std::fs::read(config.app.base_path.join(&disk.root).join(path)).ok()
}
