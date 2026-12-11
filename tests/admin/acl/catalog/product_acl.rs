//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Catalog/ProductAclTest.php`.

use laravel::testing::prelude::*;

use crate::support::product::create_simple_product;
use crate::support::{admin_session, fake, login_as_admin_with_permissions, route, route_with};

// Access Granted

#[laravel::test]
async fn should_allow_access_to_product_index_with_catalog_products_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products"]).await?;

    app.get(route("admin.catalog.products.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_a_product_with_catalog_products_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products", "catalog.products.create"]).await?;

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "simple",
            "attribute_family_id": 1,
            "sku": fake(|fake| fake.uuid().to_string()),
        }))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_editing_a_product_with_catalog_products_edit_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products", "catalog.products.edit"]).await?;

    let product = create_simple_product(json!({})).await?;

    app.get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_deleting_a_product_with_catalog_products_delete_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products", "catalog.products.delete"]).await?;

    let product = create_simple_product(json!({})).await?;

    app.delete(route_with("admin.catalog.products.delete", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_copying_a_product_with_catalog_products_copy_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products", "catalog.products.copy"]).await?;

    let product = create_simple_product(json!({})).await?;

    app.post(route_with("admin.catalog.products.copy", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_product_index_without_catalog_products_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.catalog.products.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_product_creation_without_catalog_products_create_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products"]).await?;

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "simple",
            "attribute_family_id": 1,
            "sku": fake(|fake| fake.uuid().to_string()),
        }))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_product_editing_without_catalog_products_edit_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products"]).await?;

    let product = create_simple_product(json!({})).await?;

    app.get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_product_deletion_without_catalog_products_delete_permission(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products"]).await?;

    let product = create_simple_product(json!({})).await?;

    app.delete(route_with("admin.catalog.products.delete", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_product_copying_without_catalog_products_copy_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["catalog", "catalog.products"]).await?;

    let product = create_simple_product(json!({})).await?;

    app.post(route_with("admin.catalog.products.copy", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unauthorized();
    Ok(())
}
