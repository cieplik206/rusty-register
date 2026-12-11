//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Settings/LocaleAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_locales_with_settings_locales_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["settings", "settings.locales"]).await?;

    app.get(route("admin.settings.locales.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_locales_without_settings_locales_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.settings.locales.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
