//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Settings/InventorySourceAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_inventory_sources_with_settings_inventory_sources_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.inventory_sources"]).await?;

    app.get(route("admin.settings.inventory_sources.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_an_inventory_source_with_settings_inventory_sources_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&[
        "settings",
        "settings.inventory_sources",
        "settings.inventory_sources.create",
    ])
    .await?;

    app.get(route("admin.settings.inventory_sources.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_inventory_sources_without_settings_inventory_sources_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.settings.inventory_sources.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_inventory_source_creation_without_settings_inventory_sources_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.inventory_sources"]).await?;

    app.get(route("admin.settings.inventory_sources.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
