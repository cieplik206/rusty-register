//! Port of `Webkul\User\Repositories\AdminRepository`, whose counting methods guard the last
//! admins of a store from being deleted, deactivated or moved off all access.

use std::collections::HashMap;

use laravel::container::singleton;
use laravel::db::{self, col};
use serde_json::Value;

use crate::models::user::Admin;
use crate::support::core::repositories::{create_row, delete_row, update_row};

/// The PHP class the repository's events and cache are named by.
pub const ADMIN_REPOSITORY: &str = "Webkul\\User\\Repositories\\AdminRepository";

/// `Admin::$fillable`.
const FILLABLE: [&str; 12] = [
    "name",
    "email",
    "password",
    "image",
    "api_token",
    "role_id",
    "status",
    "two_factor_secret",
    "two_factor_enabled",
    "two_factor_backup_codes",
    "two_factor_verified_at",
    "two_factor_last_used_window",
];

/// The admin repository the admin user handlers resolve. A test may swap in one whose counting
/// methods answer with given numbers (the PHP suite's partial `Mockery` mock), so a guard on the
/// last admin can be reached whatever the database holds.
#[derive(Debug, Default)]
pub struct AdminRepository {
    counts: HashMap<&'static str, u64>,
}

#[singleton]
async fn admin_repository() -> laravel::Result<AdminRepository> {
    Ok(AdminRepository::default())
}

impl AdminRepository {
    /// A repository whose named counting methods (`count`, `count_admins_with_all_access`,
    /// `count_admins_with_all_access_and_active_status`) answer with the given numbers, and
    /// whose other methods read the database.
    pub fn counting(counts: &[(&'static str, u64)]) -> Self {
        Self {
            counts: counts.iter().copied().collect(),
        }
    }

    /// `AdminRepository::count()`: how many admins the store has.
    pub async fn count(&self) -> laravel::Result<u64> {
        if let Some(count) = self.counts.get("count") {
            return Ok(*count);
        }

        db::table("admins").count().await
    }

    /// `AdminRepository::countAdminsWithAllAccess()`: how many admins hold a role with all access.
    pub async fn count_admins_with_all_access(&self) -> laravel::Result<u64> {
        if let Some(count) = self.counts.get("count_admins_with_all_access") {
            return Ok(*count);
        }

        db::table("admins")
            .left_join("roles", col("admins.role_id").eq(col("roles.id")))
            .filter(col("roles.permission_type").eq("all"))
            .count()
            .await
    }

    /// `AdminRepository::countAdminsWithAllAccessAndActiveStatus()`: how many active admins hold a
    /// role with all access.
    pub async fn count_admins_with_all_access_and_active_status(&self) -> laravel::Result<u64> {
        if let Some(count) = self.counts.get("count_admins_with_all_access_and_active_status") {
            return Ok(*count);
        }

        db::table("admins")
            .left_join("roles", col("admins.role_id").eq(col("roles.id")))
            .filter(col("admins.status").eq(true))
            .filter(col("roles.permission_type").eq("all"))
            .count()
            .await
    }

    /// `AdminRepository::create($data)`.
    pub async fn create(&self, data: &Value) -> laravel::Result<Admin> {
        let id = create_row(ADMIN_REPOSITORY, "admins", &FILLABLE, data).await?;

        Admin::find_or_fail(u32::try_from(id).unwrap_or_default()).await
    }

    /// `AdminRepository::update($data, $id)`.
    pub async fn update(&self, data: &Value, id: u32) -> laravel::Result<Admin> {
        Admin::find_or_fail(id).await?;

        update_row(ADMIN_REPOSITORY, "admins", &FILLABLE, data, u64::from(id)).await?;

        Admin::find_or_fail(id).await
    }

    /// `AdminRepository::delete($id)`.
    pub async fn delete(&self, id: u32) -> laravel::Result<()> {
        Admin::find_or_fail(id).await?;

        delete_row(ADMIN_REPOSITORY, "admins", u64::from(id)).await
    }
}
