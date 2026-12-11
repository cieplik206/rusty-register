//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Catalog/AttributeAclTest.php`.

use app::models::attribute::Attribute;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route, route_with};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_attribute_index_with_catalog_attributes_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.attributes"]).await?;

    app.get(route("admin.catalog.attributes.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_an_attribute_with_catalog_attributes_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["catalog", "catalog.attributes", "catalog.attributes.create"]).await?;

    app.get(route("admin.catalog.attributes.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_editing_an_attribute_with_catalog_attributes_edit_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.attributes", "catalog.attributes.edit"]).await?;

    let attribute = match Attribute::query()
        .filter(Attribute::is_user_defined.eq(true))
        .first()
        .await?
    {
        Some(attribute) => attribute,
        None => create!(Attribute::factory() { is_user_defined: true }).await?,
    };

    app.get(route_with("admin.catalog.attributes.edit", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_deleting_an_attribute_with_catalog_attributes_delete_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["catalog", "catalog.attributes", "catalog.attributes.delete"]).await?;

    let attribute = create!(Attribute::factory() { is_user_defined: true }).await?;

    app.delete(route_with("admin.catalog.attributes.delete", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_attribute_index_without_catalog_attributes_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.catalog.attributes.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_attribute_creation_without_catalog_attributes_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.attributes"]).await?;

    app.get(route("admin.catalog.attributes.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_attribute_editing_without_catalog_attributes_edit_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.attributes"]).await?;

    let attribute = Attribute::query().first_or_fail().await?;

    app.get(route_with("admin.catalog.attributes.edit", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_attribute_deletion_without_catalog_attributes_delete_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.attributes"]).await?;

    let attribute = create!(Attribute::factory() { is_user_defined: true }).await?;

    app.delete(route_with("admin.catalog.attributes.delete", vec![attribute.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unauthorized();
    Ok(())
}
