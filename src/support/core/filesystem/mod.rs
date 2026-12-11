//! Ports of `Webkul\Core\Enums\SupportedFilesystemEnum` and the `Webkul\Core\Filesystem` classes:
//! the disks a store may keep its media on, and moving between them.

pub mod storage_configurator;
pub mod storage_synchronizer;
pub mod sync_storage;

/// `SupportedFilesystemEnum`: the disks the store manages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportedFilesystem {
    /// The disk the application ships with, served from the site itself (`public`).
    Local,
    /// Amazon S3, and anything speaking its API (`s3`).
    S3,
    /// Cloudflare R2, which speaks the S3 API behind an account scoped endpoint (`r2`).
    R2,
}

impl SupportedFilesystem {
    /// The setting the admin records the chosen disk under.
    pub const CONFIG_KEY: &str = "file_management.general.settings.default_driver";

    /// The prefix every file management setting is recorded under.
    pub const CONFIG_PREFIX: &str = "file_management.";

    pub const ALL: [Self; 3] = [Self::Local, Self::S3, Self::R2];

    /// The disk name, the enum's backing value.
    pub fn value(self) -> &'static str {
        match self {
            Self::Local => "public",
            Self::S3 => "s3",
            Self::R2 => "r2",
        }
    }

    /// `tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|driver| driver.value() == value)
    }

    /// `currentDriver()`: the driver of `filesystems.default`, or the local one when the store
    /// does not manage that disk.
    pub fn current_driver() -> Self {
        Self::from_config(&laravel::config().filesystems.default)
    }

    /// `default()`: the disk the application ships with.
    pub fn default_driver() -> Self {
        Self::Local
    }

    /// `fromConfig($value)`: the driver of a recorded value, or the local one.
    pub fn from_config(value: &str) -> Self {
        Self::try_from_value(value).unwrap_or_else(Self::default_driver)
    }

    /// `isAvailable()`: whether the driver's adapter is built in; the S3 one is, with the `s3`
    /// feature this application enables.
    pub fn is_available(self) -> bool {
        true
    }

    /// `supportsSync()`: whether files already stored can be copied onto this driver.
    pub fn supports_sync(self) -> bool {
        match self {
            Self::Local => false,
            Self::S3 | Self::R2 => self.is_available(),
        }
    }

    /// `syncable()`: the drivers worth syncing onto, as the configuration screen records them.
    pub fn syncable() -> Vec<&'static str> {
        Self::ALL
            .into_iter()
            .filter(|driver| driver.supports_sync())
            .map(Self::value)
            .collect()
    }

    /// `requiredDiskSettings()`: the disk settings that must be present before the driver is
    /// selected.
    pub fn required_disk_settings(self) -> Vec<&'static str> {
        match self {
            Self::Local => Vec::new(),
            Self::S3 => vec!["key", "secret", "region", "bucket"],
            Self::R2 => vec!["key", "secret", "bucket", "endpoint"],
        }
    }
}
