//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Catalog/CategoryAclTest.php`.

use app::models::category::Category;
use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route, route_with};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_category_index_with_catalog_categories_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.categories"]).await?;

    app.get(route("admin.catalog.categories.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_a_category_with_catalog_categories_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["catalog", "catalog.categories", "catalog.categories.create"]).await?;

    app.get(route("admin.catalog.categories.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_editing_a_category_with_catalog_categories_edit_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.categories", "catalog.categories.edit"]).await?;

    let category = Category::query().first_or_fail().await?;

    app.get(route_with("admin.catalog.categories.edit", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_deleting_a_category_with_catalog_categories_delete_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin =
        login_as_admin_with_permissions(&["catalog", "catalog.categories", "catalog.categories.delete"]).await?;

    let category = Category::factory().create().await?;

    app.delete(route_with("admin.catalog.categories.delete", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_category_index_without_catalog_categories_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.catalog.categories.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_category_creation_without_catalog_categories_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.categories"]).await?;

    app.get(route("admin.catalog.categories.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_category_editing_without_catalog_categories_edit_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.categories"]).await?;

    let category = Category::query().first_or_fail().await?;

    app.get(route_with("admin.catalog.categories.edit", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_category_deletion_without_catalog_categories_delete_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.categories"]).await?;

    let category = Category::factory().create().await?;

    app.delete(route_with("admin.catalog.categories.delete", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unauthorized();
    Ok(())
}
