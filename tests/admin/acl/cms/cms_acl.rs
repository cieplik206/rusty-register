//! Port of `packages/Webkul/Admin/tests/Feature/Acl/Cms/CmsAclTest.php`.

use app::models::cms::Page;
use laravel::testing::prelude::*;

use crate::support::{admin_session, login_as_admin_with_permissions, route, route_with};

/// `Page::query()->first() ?? Page::factory()->create()`.
async fn first_or_new_page() -> laravel::Result<Page> {
    match Page::query().first().await? {
        Some(page) => Ok(page),
        None => Page::factory().create().await,
    }
}

// Access Granted

#[laravel::test]
async fn should_allow_access_to_cms_index_with_cms_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms"]).await?;

    app.get(route("admin.cms.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_creating_a_cms_page_with_cms_create_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms", "cms.create"]).await?;

    app.get(route("admin.cms.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_editing_a_cms_page_with_cms_edit_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms", "cms.edit"]).await?;

    let page = first_or_new_page().await?;

    app.get(route_with("admin.cms.edit", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_allow_deleting_a_cms_page_with_cms_delete_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms", "cms.delete"]).await?;

    let page = Page::factory().create().await?;

    app.delete(route_with("admin.cms.delete", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();
    Ok(())
}

// Access Denied

#[laravel::test]
async fn should_deny_access_to_cms_index_without_cms_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    app.get(route("admin.cms.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_cms_page_creation_without_cms_create_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms"]).await?;

    app.get(route("admin.cms.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_cms_page_editing_without_cms_edit_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms"]).await?;

    let page = first_or_new_page().await?;

    app.get(route_with("admin.cms.edit", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn should_deny_cms_page_deletion_without_cms_delete_permission(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["cms"]).await?;

    let page = Page::factory().create().await?;

    app.delete(route_with("admin.cms.delete", vec![page.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unauthorized();
    Ok(())
}
