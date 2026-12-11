//! Port of `packages/Webkul/Admin/tests/Feature/Settings/UsersTest.php`.

use app::models::user::{Admin, PermissionType, Role};
use app::support::translator::trans;
use app::user::admins::AdminRepository;
use laravel::hash;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use crate::support::{
    admin_session, assert_admin_authenticated_as, assert_see_text, fake, form_fields, login_as_admin, route, route_with,
};

/// `adminRepositoryCounting($counts)`: an admin repository whose counting methods answer with the
/// given numbers, so a guard that watches the last admin can be reached whatever the database
/// holds.
fn admin_repository_counting(app: &Application, counts: &[(&'static str, u64)]) {
    app.swap(AdminRepository::counting(counts));
}

/// `fake()->password()`.
fn password() -> String {
    fake(|f| f.alphanumeric(12))
}

/// `UploadedFile::fake()->image($name)`: a 10x10 PNG under the given name.
fn fake_image(name: &str) -> Attachment {
    Attachment::fake_image("image.png", 10, 10).named(name)
}

// Index

#[laravel::test]
async fn should_return_the_user_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.users.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.users.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_user_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.users.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_admin_user(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.name());
    let email = fake(|f| f.email());
    let password = password();

    // `postJson` with an `UploadedFile` sends the file alongside the JSON fields.
    let response = app
        .post(route("admin.settings.users.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("image[0]", fake_image("avatar.jpg"))
        .form(form_fields(json!({
            "name": name,
            "role_id": 1,
            "email": email,
            "password": password,
            "password_confirmation": password,
        })))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.users.create-success", &[]));

    app.assert_database_has("admins", json!({ "name": name, "email": email, "role_id": 1 }))
        .await;

    let stored = Admin::query().filter(Admin::email.eq(&email)).first_or_fail().await?;
    let hash = stored.password.as_ref().map(|hash| hash.as_str()).unwrap_or_default();
    assert!(hash::check(&password, hash).await);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.users.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["email"])
        .assert_invalid(&["role_id"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_password_confirmation_is_missing_on_store(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.users.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "password": "admin123" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password_confirmation"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_the_email_belongs_to_another_admin_on_store(
    app: Application,
) -> laravel::Result<()> {
    let existing = Admin::factory().create().await?;

    let admin = login_as_admin().await?;

    let password = password();

    app.post(route("admin.settings.users.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": fake(|f| f.name()),
            "role_id": 1,
            "email": existing.email,
            "password": password,
            "password_confirmation": password,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_reject_a_tampered_avatar_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let password = password();

    app.post(route("admin.settings.users.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("image[0]", fake_image("avatar.php"))
        .form(form_fields(json!({
            "name": fake(|f| f.name()),
            "role_id": 1,
            "email": fake(|f| f.email()),
            "password": password,
            "password_confirmation": password,
        })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image.0", "The Image field")]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_user_details_and_roles_for_edit(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.settings.users.edit", vec![user.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response
        .assert_ok()
        .assert_json_path("user.id", user.id)
        .assert_json_path("user.email", &user.email);

    // `assertJsonPath('roles.*.id', fn (array $ids) => in_array($admin->role_id, $ids))`.
    let role_ids: Vec<serde_json::Value> = response.json()["roles"]
        .as_array()
        .map(|roles| roles.iter().map(|role| role["id"].clone()).collect())
        .unwrap_or_default();
    assert!(
        role_ids.contains(&json!(user.role_id)),
        "the roles {role_ids:?} don't include the admin's role {}",
        user.role_id
    );
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_an_admin_that_does_not_exist_on_edit(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with("admin.settings.users.edit", vec![999999.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_admin_user(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    let admin = login_as_admin().await?;

    let email = fake(|f| f.email());
    let password = password();

    let response = app
        .put(route("admin.settings.users.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("image[0]", fake_image("avatar.jpg"))
        .form(form_fields(json!({
            "id": user.id,
            "name": user.name,
            "role_id": 1,
            "email": email,
            "password": password,
            "password_confirmation": password,
        })))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.users.update-success", &[]));

    app.assert_database_has("admins", json!({ "id": user.id, "name": user.name, "email": email }))
        .await;

    let fresh = Admin::find_or_fail(user.id).await?;
    let hash = fresh.password.as_ref().map(|hash| hash.as_str()).unwrap_or_default();
    assert!(hash::check(&password, hash).await);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": user.id, "password": "admin123" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["email"])
        .assert_invalid(&["role_id"])
        .assert_invalid(&["password_confirmation"]);
    Ok(())
}

#[laravel::test]
async fn should_reject_a_tampered_avatar_on_update(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    let admin = login_as_admin().await?;

    let password = password();

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("image[0]", fake_image("avatar.php"))
        .form(form_fields(json!({
            "id": user.id,
            "name": user.name,
            "role_id": 1,
            "email": fake(|f| f.email()),
            "password": password,
            "password_confirmation": password,
        })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image.0", "The Image field")]);
    Ok(())
}

#[laravel::test]
async fn should_update_a_user_without_a_new_image(app: Application) -> laravel::Result<()> {
    let mut admin = Admin::factory().create().await?;

    update!(admin {
        image: Some("avatar.jpg".to_owned())
    })
    .await?;

    let admin = Admin::find_or_fail(admin.id).await?;

    let password = password();

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": admin.id,
            "name": admin.name,
            "image": { "image": "" },
            "role_id": 1,
            "email": fake(|f| f.email()),
            "password": password,
            "password_confirmation": password,
        }))
        .await
        .assert_ok();

    app.assert_database_has("admins", json!({ "id": admin.id, "image": admin.image }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_deactivate_the_only_active_admin_with_all_access(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    admin_repository_counting(&app, &[("count_admins_with_all_access_and_active_status", 1)]);

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": admin.id,
            "name": admin.name,
            "email": admin.email,
            "role_id": admin.role_id,
            "password": "",
        }))
        .await
        .assert_session_has(
            "error",
            trans("admin::app.settings.users.cannot-change", &[("name", "status")]),
        );

    app.assert_database_has("admins", json!({ "id": admin.id, "status": true }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_move_the_only_admin_with_all_access_to_another_role(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    let narrower_role = create!(Role::factory() {
        permission_type: PermissionType::Custom,
        permissions: Some(json!(["settings", "settings.users"])),
    })
    .await?;

    admin_repository_counting(&app, &[("count_admins_with_all_access", 1)]);

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "role_id": narrower_role.id,
            "status": 1,
            "password": "",
        }))
        .await
        .assert_session_has(
            "error",
            trans("admin::app.settings.users.cannot-change", &[("name", "role")]),
        );

    app.assert_database_has("admins", json!({ "id": user.id, "role_id": user.role_id }))
        .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_another_admin_user(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.settings.users.delete", vec![user.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.users.delete-success", &[]));

    app.assert_database_missing("admins", json!({ "id": user.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_allow_deleting_yourself_via_the_delete_endpoint(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.settings.users.delete", vec![admin.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response
        .assert_forbidden()
        .assert_json_path("message", trans("admin::app.settings.users.delete-self-error", &[]));

    app.assert_database_has("admins", json!({ "id": admin.id })).await;

    assert_admin_authenticated_as(&response, &admin);
    Ok(())
}

#[laravel::test]
async fn should_not_delete_the_last_admin(app: Application) -> laravel::Result<()> {
    let user = Admin::factory().create().await?;

    admin_repository_counting(&app, &[("count", 1)]);

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.users.delete", vec![user.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("admin::app.settings.users.last-delete-error", &[]));

    app.assert_database_has("admins", json!({ "id": user.id })).await;
    Ok(())
}

// Delete Self

#[laravel::test]
async fn should_delete_self_with_password_confirmation(app: Application) -> laravel::Result<()> {
    let password = password();

    let admin = create!(Admin::factory() {
        password: Some(hash::make(&password).await?),
    })
    .await?;

    app.put(route("admin.settings.users.destroy"))
        .with_session(admin_session(&admin))
        .json(json!({ "password": password }))
        .await
        .assert_ok()
        .assert_json_path("redirectUrl", route("admin.session.create"))
        .assert_json_path("message", trans("admin::app.settings.users.delete-success", &[]));

    app.assert_database_missing("admins", json!({ "id": admin.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_self_when_no_other_admin_is_left(app: Application) -> laravel::Result<()> {
    let password = password();

    let admin = create!(Admin::factory() {
        password: Some(hash::make(&password).await?),
    })
    .await?;

    admin_repository_counting(&app, &[("count", 1)]);

    app.put(route("admin.settings.users.destroy"))
        .with_session(admin_session(&admin))
        .json(json!({ "password": password }))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("admin::app.settings.users.last-delete-error", &[]));

    app.assert_database_has("admins", json!({ "id": admin.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_self_with_a_wrong_password(app: Application) -> laravel::Result<()> {
    let admin = create!(Admin::factory() {
        password: Some(hash::make(password()).await?),
    })
    .await?;

    app.put(route("admin.settings.users.destroy"))
        .with_session(admin_session(&admin))
        .json(json!({ "password": "not-the-password" }))
        .await
        .assert_not_found()
        .assert_json_path("message", trans("admin::app.settings.users.incorrect-password", &[]));

    app.assert_database_has("admins", json!({ "id": admin.id })).await;
    Ok(())
}
