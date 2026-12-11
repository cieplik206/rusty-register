//! Port of Laravel's maintenance mode (`Illuminate\Foundation\MaintenanceModeManager`), which
//! Bagisto's `CheckForMaintenanceMode` middleware reads on top of each channel's own switch.

use std::sync::{PoisonError, RwLock};

use serde_json::Value;

/// `config('app.maintenance.driver')` of an application that changed it at run time, and the
/// `array` driver's payload. Registered in the application's configuration, so each test's
/// application keeps its own.
#[derive(Debug, Default)]
pub struct Maintenance {
    driver: RwLock<Option<Driver>>,
}

#[derive(Debug)]
enum Driver {
    /// `FileBasedMaintenanceMode`: `storage/framework/down`, seen by every worker.
    File,
    /// `ArrayMaintenanceMode` (`array`): this application only, `None` while it is up.
    Array(Option<Value>),
}

/// Runs `read` on the application's maintenance state, or answers `None` outside an application or
/// while the `file` driver (the default) is in use.
fn with_array_driver<R>(read: impl FnOnce(&mut Option<Value>) -> R) -> Option<R> {
    laravel::context::Context::current()?;

    let config = laravel::config();
    let maintenance = config.get::<Maintenance>()?;
    let mut driver = maintenance.driver.write().unwrap_or_else(PoisonError::into_inner);

    match &mut *driver {
        Some(Driver::Array(payload)) => Some(read(payload)),
        Some(Driver::File) | None => None,
    }
}

/// `config(['app.maintenance.driver' => $driver])`: where maintenance mode is recorded, `file`
/// (seen by every worker) or `array` (this application only), for the rest of the application.
///
/// Laravel's `cache` driver (`CacheBasedMaintenanceMode`) has no counterpart; it falls back to
/// `file`.
///
/// # Panics
///
/// Panics outside an application.
pub fn use_driver(driver: &str) {
    let config = laravel::config();
    let maintenance = config
        .get::<Maintenance>()
        .expect("the application registers its maintenance mode");

    *maintenance.driver.write().unwrap_or_else(PoisonError::into_inner) = Some(match driver {
        "array" => Driver::Array(None),
        _ => Driver::File,
    });
}

/// Port of `app()->maintenanceMode()->activate($payload)`: puts the application into maintenance
/// mode with the payload `php artisan down` records (`secret`, `redirect`, `template`, `retry`,
/// `refresh`, `status`).
///
/// The `file` driver, Laravel's default (`FileBasedMaintenanceMode`), writes the payload to
/// `storage/framework/down`.
pub async fn activate(payload: Value) -> laravel::Result<()> {
    let mut payload = Some(payload);
    if with_array_driver(|stored| *stored = payload.take()).is_some() {
        return Ok(());
    }

    let path = down_file();

    if let Some(directory) = path.parent() {
        tokio::fs::create_dir_all(directory).await?;
    }

    tokio::fs::write(&path, serde_json::to_vec_pretty(&payload.unwrap_or_default())?).await?;

    Ok(())
}

/// Port of `app()->maintenanceMode()->deactivate()`: takes the application out of maintenance
/// mode, removing the `file` driver's `storage/framework/down`.
pub async fn deactivate() -> laravel::Result<()> {
    if with_array_driver(|stored| *stored = None).is_some() {
        return Ok(());
    }

    match tokio::fs::remove_file(down_file()).await {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// Port of `app()->isDownForMaintenance()`: whether the `file` driver's
/// `storage/framework/down` is in place.
pub fn active() -> bool {
    with_array_driver(|stored| stored.is_some()).unwrap_or_else(|| down_file().exists())
}

/// Port of `app()->maintenanceMode()->data()`: the payload maintenance mode was activated with.
pub async fn data() -> laravel::Result<Value> {
    if let Some(payload) = with_array_driver(|stored| stored.clone()) {
        return Ok(payload.unwrap_or(Value::Null));
    }

    Ok(serde_json::from_slice(&tokio::fs::read(down_file()).await?)?)
}

/// `storage_path('framework/down')`.
fn down_file() -> std::path::PathBuf {
    laravel::config().app.storage_path("framework/down")
}
