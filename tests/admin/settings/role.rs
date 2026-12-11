//! Port of `packages/Webkul/Admin/tests/Feature/Settings/RoleTest.php`.

use app::models::user::{Admin, PermissionType, Role};
use app::support::acl;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `fake()->randomElement(['custom', 'all'])`.
fn permission_type() -> String {
    fake(|f| f.pick(&["custom", "all"]).to_string())
}

// Index

#[laravel::test]
async fn should_return_the_role_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.roles.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.roles.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.settings.roles.index.create-btn", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_role_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.roles.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_role_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.roles.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.roles.create.title", &[]));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_role(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(2));
    let permission_type = permission_type();
    let description = fake(|f| f.sentence());

    // `acl()->getRoles()->random()`.
    let mut permissions: Vec<String> = acl::roles().values().cloned().collect();
    permissions.sort_unstable();
    let permission = fake(move |f| f.pick(&permissions).clone());

    app.post(route("admin.settings.roles.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "permission_type": permission_type,
            "description": description,
            "permissions": [permission],
        }))
        .await
        .assert_redirect_to(route("admin.settings.roles.index"))
        .assert_session_has("success", trans("admin::app.settings.roles.create-success", &[]));

    app.assert_database_has(
        "roles",
        json!({
            "name": name,
            "permission_type": permission_type,
            "description": description,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_a_custom_role_names_no_permissions_on_store(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.roles.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": fake(|f| f.words(2)),
            "permission_type": "custom",
            "description": fake(|f| f.sentence()),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["permissions"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.roles.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["description"])
        .assert_invalid(&["permission_type"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_role_edit_page(app: Application) -> laravel::Result<()> {
    let role = Role::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.settings.roles.edit", vec![role.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.roles.edit.title", &[]));
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_role(app: Application) -> laravel::Result<()> {
    let role = Role::factory().create().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(2));
    let permission_type = permission_type();
    let description = fake(|f| f.sentence());

    app.put(route_with("admin.settings.roles.update", vec![role.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "permission_type": permission_type,
            "description": description,
        }))
        .await
        .assert_redirect_to(route("admin.settings.roles.index"))
        .assert_session_has("success", trans("admin::app.settings.roles.update-success", &[]));

    app.assert_database_has(
        "roles",
        json!({
            "id": role.id,
            "name": name,
            "permission_type": permission_type,
            "description": description,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_replace_the_permissions_of_a_custom_role_on_update(app: Application) -> laravel::Result<()> {
    let role = create!(Role::factory() {
        permission_type: PermissionType::Custom,
        permissions: Some(json!(["sales", "sales.orders"])),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.roles.update", vec![role.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": role.name,
            "permission_type": "custom",
            "description": fake(|f| f.sentence()),
            "permissions": ["catalog", "catalog.products"],
        }))
        .await
        .assert_redirect_to(route("admin.settings.roles.index"));

    assert_eq!(
        Role::find_or_fail(role.id).await?.permissions,
        Some(json!(["catalog", "catalog.products"]))
    );
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let role = Role::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.settings.roles.update", vec![role.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["description"])
        .assert_invalid(&["permission_type"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_role(app: Application) -> laravel::Result<()> {
    let role = Role::factory().create().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.roles.delete", vec![role.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.settings.roles.delete-success", &[]));

    app.assert_database_missing("roles", json!({ "id": role.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_a_role_that_has_admins_assigned(app: Application) -> laravel::Result<()> {
    let role = Role::factory().create().await?;

    let assigned = create!(Admin::factory() { role_id: role.id }).await?;

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.roles.delete", vec![role.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("admin::app.settings.roles.being-used", &[]));

    app.assert_database_has("roles", json!({ "id": role.id })).await;

    app.assert_database_has("admins", json!({ "id": assigned.id, "role_id": role.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_role_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.roles.delete", vec![999999.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}
