//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Catalog/AttributeFamilyAclTest.php`.

use app::models::attribute::AttributeFamily;
use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route, route_with};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_attribute_family_index_with_catalog_families_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.families"]).await?;

    app.get(route("admin.catalog.families.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_an_attribute_family_with_catalog_families_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.families", "catalog.families.create"]).await?;

    app.get(route("admin.catalog.families.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_editing_an_attribute_family_with_catalog_families_edit_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.families", "catalog.families.edit"]).await?;

    let family = AttributeFamily::query().first_or_fail().await?;

    app.get(route_with("admin.catalog.families.edit", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_attribute_family_index_without_catalog_families_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.catalog.families.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_attribute_family_creation_without_catalog_families_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.families"]).await?;

    app.get(route("admin.catalog.families.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_attribute_family_editing_without_catalog_families_edit_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.families"]).await?;

    let family = AttributeFamily::query().first_or_fail().await?;

    app.get(route_with("admin.catalog.families.edit", vec![family.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}
