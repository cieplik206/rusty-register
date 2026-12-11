//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Settings/Tax/TaxCategoryAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_tax_categories_with_settings_taxes_tax_categories_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["settings", "settings.taxes", "settings.taxes.tax_categories"]).await?;

    app.get(route("admin.settings.taxes.categories.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_tax_categories_without_settings_taxes_tax_categories_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.settings.taxes.categories.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
