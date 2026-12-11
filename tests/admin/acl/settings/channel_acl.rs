//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Settings/ChannelAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_channels_with_settings_channels_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.channels"]).await?;

    app.get(route("admin.settings.channels.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_a_channel_with_settings_channels_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.channels", "settings.channels.create"]).await?;

    app.get(route("admin.settings.channels.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_channels_without_settings_channels_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.settings.channels.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_channel_creation_without_settings_channels_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.channels"]).await?;

    app.get(route("admin.settings.channels.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
