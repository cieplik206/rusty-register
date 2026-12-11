//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Settings/RoleAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_roles_with_settings_roles_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.roles"]).await?;

    app.get(route("admin.settings.roles.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_a_role_with_settings_roles_create_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.roles", "settings.roles.create"]).await?;

    app.get(route("admin.settings.roles.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_roles_without_settings_roles_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.settings.roles.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_role_creation_without_settings_roles_create_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.roles"]).await?;

    app.get(route("admin.settings.roles.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
