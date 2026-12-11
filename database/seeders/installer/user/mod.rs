//! The administrator role and the first administrator (`User\DatabaseSeeder`, `DatabaseManager::createAdminUser()`).

mod admins;
mod roles;

pub use admins::create_admin;

use super::InstallParameters;

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    roles::seed(params).await?;
    admins::seed().await?;

    Ok(())
}
