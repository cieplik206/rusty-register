//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Settings/DataTransferAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_data_transfer_with_settings_data_transfer_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["settings", "settings.data_transfer", "settings.data_transfer.imports"])
            .await?;

    app.get(route("admin.settings.data_transfer.imports.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_data_transfer_without_settings_data_transfer_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.settings.data_transfer.imports.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
