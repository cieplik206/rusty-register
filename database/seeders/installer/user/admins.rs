//! `AdminsTableSeeder` and `DatabaseManager::createAdminUser()`.
//!
//! `bagisto:install` runs the seeder with `skip_admin_creation`, so it only clears the table, and
//! then creates the administrator from the installer's credentials.

use laravel::db::{self, values};
use laravel::hash;

use crate::seeders::installer::{AdminAccount, sync_sequences};

pub async fn seed() -> laravel::Result<()> {
    db::table("admins").delete().await?;

    Ok(())
}

pub async fn create_admin(admin: &AdminAccount) -> laravel::Result<()> {
    let now = laravel::now();
    let password = hash::make(&admin.password).await?;

    db::table("admins")
        .insert(values! {
            id: 1,
            name: &admin.name,
            email: &admin.email,
            password: password.as_ref(),
            role_id: 1,
            status: true,
            created_at: &now,
            updated_at: &now,
        })
        .await?;

    sync_sequences(&["admins"]).await
}
