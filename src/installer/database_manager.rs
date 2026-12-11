//! Port of `Webkul\Installer\Helpers\DatabaseManager`: the database steps of an install, each
//! reporting a failure and answering `false` rather than failing the caller.

use laravel::db;

use super::artisan;
use crate::seeders::installer::{self, AdminAccount, InstallParameters, product};

pub use crate::http::middleware::installer::is_installed;

/// `DatabaseManager::DEFAULT_ADMIN_NAME`.
pub const DEFAULT_ADMIN_NAME: &str = "Admin";

/// `DatabaseManager::DEFAULT_ADMIN_EMAIL`.
pub const DEFAULT_ADMIN_EMAIL: &str = "admin@example.com";

/// `DatabaseManager::DEFAULT_ADMIN_PASSWORD`.
pub const DEFAULT_ADMIN_PASSWORD: &str = "admin123";

/// `checkDatabaseConnection()`: whether the default connection reaches its database.
pub async fn check_database_connection() -> bool {
    match db::query!("SELECT 1").select().await {
        Ok(_) => true,
        Err(error) => {
            laravel::report(error);

            false
        }
    }
}

/// `migrateFresh()`: `Artisan::call('migrate:fresh')`.
pub async fn migrate_fresh() -> bool {
    succeeded(artisan::run(&["migrate:fresh"]).await)
}

/// `seed($parameters)`: `DatabaseSeeder::run($parameters)` with `skip_admin_creation`.
pub async fn seed(params: &InstallParameters) -> bool {
    reported(installer::seed_database(params).await)
}

/// `seedSampleProducts($parameters)`: the `ProductTableSeeder`, then a full reindex.
pub async fn seed_sample_products(params: &InstallParameters) -> bool {
    if !reported(product::run(params).await) {
        return false;
    }

    succeeded(artisan::run(&["indexer:index", "--mode=full", "--quiet"]).await)
}

/// `createAdminUser($data)`: the administrator with id 1, each detail not given defaulting.
pub async fn create_admin_user(name: Option<String>, email: Option<String>, password: Option<String>) -> bool {
    let admin = AdminAccount {
        name: name.unwrap_or_else(|| DEFAULT_ADMIN_NAME.to_owned()),
        email: email.unwrap_or_else(|| DEFAULT_ADMIN_EMAIL.to_owned()),
        password: password.unwrap_or_else(|| DEFAULT_ADMIN_PASSWORD.to_owned()),
    };

    reported(installer::create_admin(&admin).await)
}

/// `try { ...; return true; } catch (Exception $e) { report($e); return false; }`.
fn reported(result: laravel::Result<()>) -> bool {
    match result {
        Ok(()) => true,
        Err(error) => {
            laravel::report(error);

            false
        }
    }
}

/// An `Artisan::call()` that threw: the command, run in its own process, failed.
fn succeeded(result: laravel::Result<laravel::process::ProcessResult>) -> bool {
    match result {
        Ok(result) if result.successful() => true,
        Ok(result) => {
            laravel::report(laravel::Error::msg(format!(
                "{}{}",
                result.output(),
                result.error_output()
            )));

            false
        }
        Err(error) => {
            laravel::report(error);

            false
        }
    }
}
