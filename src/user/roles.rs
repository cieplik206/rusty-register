//! Port of `Webkul\User\Repositories\RoleRepository`.

use serde_json::Value;

use crate::models::user::Role;
use crate::support::core::repositories::{create_row, delete_row, update_row};

/// The PHP class the repository's events and cache are named by.
pub const ROLE_REPOSITORY: &str = "Webkul\\User\\Repositories\\RoleRepository";

/// `Role::$fillable`.
const FILLABLE: [&str; 4] = ["name", "description", "permission_type", "permissions"];

/// `RoleRepository::create($data)`.
pub async fn create(data: &Value) -> laravel::Result<Role> {
    let id = create_row(ROLE_REPOSITORY, "roles", &FILLABLE, data).await?;

    Role::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}

/// `RoleRepository::update($data, $id)`.
pub async fn update(data: &Value, id: u32) -> laravel::Result<Role> {
    Role::find_or_fail(id).await?;

    update_row(ROLE_REPOSITORY, "roles", &FILLABLE, data, u64::from(id)).await?;

    Role::find_or_fail(id).await
}

/// `RoleRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    Role::find_or_fail(id).await?;

    delete_row(ROLE_REPOSITORY, "roles", u64::from(id)).await
}
