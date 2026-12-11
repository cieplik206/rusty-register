//! Port of `packages/Webkul/Admin/tests/Feature/Settings/RoleEscalationTest.php`.

#![allow(non_snake_case)]

use app::models::user::{Admin, PermissionType, Role};
use app::support::routes::Param;
use app::support::translator::trans;
use app::user::bouncer::{self, AclTreeItem};
use laravel::model::create;
use laravel::str::random;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, fake, form_fields, route, route_with};

/// What `beforeEach` sets up: a custom role managing only users and roles, the seeded
/// Administrator role, and an admin of the restricted role.
struct Bench {
    restricted_role: Role,
    administrator_role: Role,
    restricted_admin: Admin,
}

/// `beforeEach`.
async fn bench() -> laravel::Result<Bench> {
    let restricted_role = create!(Role::factory() {
        permission_type: PermissionType::Custom,
        permissions: Some(json!([
            "settings",
            "settings.users",
            "settings.users.create",
            "settings.users.edit",
            "settings.users.delete",
            "settings.roles",
            "settings.roles.create",
            "settings.roles.edit",
            "settings.roles.delete",
        ])),
    })
    .await?;

    let administrator_role = Role::query()
        .filter(Role::permission_type.eq(PermissionType::All))
        .first_or_fail()
        .await?;

    let restricted_admin = create!(Admin::factory() {
        role_id: restricted_role.id
    })
    .await?;

    Ok(Bench {
        restricted_role,
        administrator_role,
        restricted_admin,
    })
}

/// `newAdminPayload($role)`: the payload creating an admin with the given role.
fn new_admin_payload(role: &Role) -> Value {
    json!({
        "name": fake(|f| f.name()),
        // `fake()->unique()->safeEmail()`.
        "email": fake(|f| f.unique().email()),
        "password": "admin123",
        "password_confirmation": "admin123",
        "role_id": role.id,
        "status": 1,
    })
}

/// `getJson($url, ['X-Requested-With' => 'XMLHttpRequest'])` of a datagrid filtered by `filter`
/// to one record, as `signed_in`: that record's actions.
async fn listed_actions(app: &Application, index: &str, filter: &str, id: u32, signed_in: &Admin) -> Value {
    let response = app
        .get(route_with(
            index,
            vec![Param::Named(format!("filters[{filter}][0]"), id.to_string())],
        ))
        .with_session(admin_session(signed_in))
        .header("accept", "application/json")
        .header("x-requested-with", "XMLHttpRequest")
        .await;

    response.assert_ok().assert_json_count_at("records", 1);

    response.json()["records"][0]["actions"].clone()
}

/// `listedActionsForAdmin($admin)`: the actions the admin listing offers the signed in admin for
/// the given admin.
async fn listed_actions_for_admin(app: &Application, admin: &Admin, signed_in: &Admin) -> Value {
    listed_actions(app, "admin.settings.users.index", "user_id", admin.id, signed_in).await
}

/// `listedActionsForRole($role)`: the actions the role listing offers the signed in admin for the
/// given role.
async fn listed_actions_for_role(app: &Application, role: &Role, signed_in: &Admin) -> Value {
    listed_actions(app, "admin.settings.roles.index", "id", role.id, signed_in).await
}

/// `aclTreeKeys($items)`: the keys of every ACL item in the tree, parents before their children.
fn acl_tree_keys(items: &[AclTreeItem]) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| std::iter::once(item.key.clone()).chain(acl_tree_keys(&item.children)))
        .collect()
}

// Users

#[laravel::test]
async fn should_not_let_an_admin_give_themselves_a_role_with_permissions_they_do_not_hold(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&bench.restricted_admin))
        .json(json!({
            "id": bench.restricted_admin.id,
            "name": bench.restricted_admin.name,
            "email": bench.restricted_admin.email,
            "role_id": bench.administrator_role.id,
            "status": 1,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["role_id"]);

    assert_eq!(
        Admin::find_or_fail(bench.restricted_admin.id).await?.role_id,
        bench.restricted_role.id
    );
    Ok(())
}

#[laravel::test]
async fn should_not_let_an_admin_create_a_user_with_a_role_with_permissions_they_do_not_hold(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let payload = new_admin_payload(&bench.administrator_role);

    app.post(route("admin.settings.users.store"))
        .with_session(admin_session(&bench.restricted_admin))
        .json(payload.clone())
        .await
        .assert_unprocessable()
        .assert_invalid(&["role_id"]);

    app.assert_database_missing("admins", json!({ "email": payload["email"] }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_still_let_an_admin_create_a_user_with_a_role_within_their_own_permissions(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let narrower_role = create!(Role::factory() {
        permission_type: PermissionType::Custom,
        permissions: Some(json!(["settings", "settings.users"])),
    })
    .await?;

    let payload = new_admin_payload(&narrower_role);

    app.post(route("admin.settings.users.store"))
        .with_session(admin_session(&bench.restricted_admin))
        .json(payload.clone())
        .await
        .assert_ok();

    app.assert_database_has(
        "admins",
        json!({ "email": payload["email"], "role_id": narrower_role.id }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_only_offer_the_roles_an_admin_may_grant(app: Application) -> laravel::Result<()> {
    let bench = bench().await?;

    let response = app
        .get(route_with(
            "admin.settings.users.edit",
            vec![bench.restricted_admin.id.into()],
        ))
        .with_session(admin_session(&bench.restricted_admin))
        .header("accept", "application/json")
        .await;

    response.assert_ok();

    let role_ids: Vec<Value> = response.json()["roles"]
        .as_array()
        .map(|roles| roles.iter().map(|role| role["id"].clone()).collect())
        .unwrap_or_default();

    assert!(role_ids.contains(&json!(bench.restricted_role.id)));
    assert!(!role_ids.contains(&json!(bench.administrator_role.id)));
    Ok(())
}

#[laravel::test]
async fn should_not_let_an_admin_change_or_delete_a_user_whose_role_has_permissions_they_do_not_hold(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let administrator = create!(Admin::factory() {
        role_id: bench.administrator_role.id
    })
    .await?;

    app.get(route_with("admin.settings.users.edit", vec![administrator.id.into()]))
        .with_session(admin_session(&bench.restricted_admin))
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    app.put(route("admin.settings.users.update"))
        .with_session(admin_session(&bench.restricted_admin))
        .json(json!({
            "id": administrator.id,
            "name": administrator.name,
            "email": administrator.email,
            "password": "taken-over",
            "password_confirmation": "taken-over",
            "role_id": bench.restricted_role.id,
            "status": 1,
        }))
        .await
        .assert_forbidden();

    app.delete(route_with("admin.settings.users.delete", vec![administrator.id.into()]))
        .with_session(admin_session(&bench.restricted_admin))
        .json(json!({}))
        .await
        .assert_forbidden();

    app.assert_database_has(
        "admins",
        json!({
            "id": administrator.id,
            "role_id": bench.administrator_role.id,
            "password": administrator.password.as_ref().map(|password| password.as_str()),
        }),
    )
    .await;
    Ok(())
}

// Roles

/// `it('should not let an admin create a role with permissions they do not hold')`.
async fn should_not_let_an_admin_create_a_role_with_permissions_they_do_not_hold(
    app: Application,
    role: Value,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let name = format!("Escalated {}", random(10));

    let mut payload = json!({ "name": name, "description": "Escalated" });
    if let (Value::Object(payload), Value::Object(role)) = (&mut payload, role) {
        payload.extend(role);
    }

    app.post(route("admin.settings.roles.store"))
        .with_session(admin_session(&bench.restricted_admin))
        .form(form_fields(payload))
        .await
        .assert_redirect_to(route("admin.settings.roles.index"))
        .assert_session_has(
            "error",
            trans("admin::app.settings.roles.permissions-not-grantable", &[]),
        );

    app.assert_database_missing("roles", json!({ "name": name })).await;
    Ok(())
}

#[laravel::test]
async fn should_not_let_an_admin_create_a_role_with_permissions_they_do_not_hold__dataset_all_access(
    app: Application,
) -> laravel::Result<()> {
    should_not_let_an_admin_create_a_role_with_permissions_they_do_not_hold(app, json!({ "permission_type": "all" }))
        .await
}

#[laravel::test]
async fn should_not_let_an_admin_create_a_role_with_permissions_they_do_not_hold__dataset_permissions_outside_their_own(
    app: Application,
) -> laravel::Result<()> {
    should_not_let_an_admin_create_a_role_with_permissions_they_do_not_hold(
        app,
        json!({ "permission_type": "custom", "permissions": ["catalog", "catalog.products"] }),
    )
    .await
}

#[laravel::test]
async fn should_not_let_an_admin_widen_their_own_role_or_change_a_role_above_them(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    app.put(route_with(
        "admin.settings.roles.update",
        vec![bench.restricted_role.id.into()],
    ))
    .with_session(admin_session(&bench.restricted_admin))
    .form(form_fields(json!({
        "name": bench.restricted_role.name,
        "description": "Restricted",
        "permission_type": "all",
    })))
    .await
    .assert_redirect_to(route("admin.settings.roles.index"))
    .assert_session_has(
        "error",
        trans("admin::app.settings.roles.permissions-not-grantable", &[]),
    );

    app.put(route_with(
        "admin.settings.roles.update",
        vec![bench.administrator_role.id.into()],
    ))
    .with_session(admin_session(&bench.restricted_admin))
    .form(form_fields(json!({
        "name": bench.administrator_role.name,
        "description": "Administrator",
        "permission_type": "custom",
        "permissions": ["settings"],
    })))
    .await
    .assert_redirect_to(route("admin.settings.roles.index"))
    .assert_session_has(
        "error",
        trans("admin::app.settings.roles.permissions-not-grantable", &[]),
    );

    app.delete(route_with(
        "admin.settings.roles.delete",
        vec![bench.administrator_role.id.into()],
    ))
    .with_session(admin_session(&bench.restricted_admin))
    .json(json!({}))
    .await
    .assert_forbidden()
    .assert_json_path(
        "message",
        trans("admin::app.settings.roles.permissions-not-grantable", &[]),
    );

    assert_eq!(
        Role::find_or_fail(bench.restricted_role.id).await?.permission_type,
        PermissionType::Custom
    );
    assert_eq!(
        Role::find_or_fail(bench.administrator_role.id).await?.permission_type,
        PermissionType::All
    );
    Ok(())
}

// Listings

#[laravel::test]
async fn should_only_offer_the_user_actions_an_admin_may_take_in_the_users_listing(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let administrator = create!(Admin::factory() {
        role_id: bench.administrator_role.id
    })
    .await?;

    let actions = listed_actions_for_admin(&app, &administrator, &bench.restricted_admin).await;
    assert!(
        actions.as_array().is_some_and(Vec::is_empty),
        "expected no actions, got {actions}"
    );

    let actions = listed_actions_for_admin(&app, &bench.restricted_admin, &bench.restricted_admin).await;
    let indices: Vec<Value> = actions
        .as_array()
        .map(|actions| actions.iter().map(|action| action["index"].clone()).collect())
        .unwrap_or_default();
    assert_eq!(indices, vec![json!("edit"), json!("delete")]);
    Ok(())
}

#[laravel::test]
async fn should_only_offer_the_role_actions_an_admin_may_take_in_the_roles_listing(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let actions = listed_actions_for_role(&app, &bench.administrator_role, &bench.restricted_admin).await;
    assert!(
        actions.as_array().is_some_and(Vec::is_empty),
        "expected no actions, got {actions}"
    );

    let actions = listed_actions_for_role(&app, &bench.restricted_role, &bench.restricted_admin).await;
    assert_eq!(actions.as_array().map(Vec::len), Some(2));
    Ok(())
}

// Permission Tree

#[laravel::test]
async fn should_only_offer_the_permissions_an_admin_holds_when_a_role_is_created(
    app: Application,
) -> laravel::Result<()> {
    let bench = bench().await?;

    let keys = acl_tree_keys(&bouncer::grantable_acl_items(&bench.restricted_admin).await?);

    for key in ["settings", "settings.users", "settings.roles.delete"] {
        assert!(keys.iter().any(|held| held == key), "expected {key} among {keys:?}");
    }
    for key in ["catalog", "sales", "settings.channels"] {
        assert!(!keys.iter().any(|held| held == key), "expected no {key} among {keys:?}");
    }

    app.get(route("admin.settings.roles.create"))
        .with_session(admin_session(&bench.restricted_admin))
        .await
        .assert_ok()
        .assert_dont_see_html(r#"<option value="all">"#);
    Ok(())
}
