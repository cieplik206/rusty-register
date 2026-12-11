//! Port of `packages/Webkul/Admin/tests/Feature/User/SessionTest.php`.

use app::http::auth::admin::SESSION_KEY;
use app::models::user::{Admin, PermissionType, Role};
use laravel::hash;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::support::{assert_admin_authenticated_as, assert_admin_guest, form_fields, route};

/// `adminLimitedTo()`: an admin whose role carries only the given permissions, and so never
/// reaches the dashboard the sign in would otherwise land on.
async fn admin_limited_to(permissions: &[&str]) -> laravel::Result<Admin> {
    let role = create!(Role::factory() {
        permission_type: PermissionType::Custom,
        permissions: Some(json!(permissions)),
    })
    .await?;

    create!(Admin::factory() {
        password: Some(hash::make("admin123").await?),
        status: true,
        role_id: role.id,
    })
    .await
}

/// `signInThroughForm()`: sign an admin in through the login form. The returned response carries
/// the session cookie into the requests that follow (`withCookie`), the way a browser would.
async fn sign_in_through_form(app: &Application) -> laravel::Result<(Admin, TestResponse)> {
    let admin = create!(Admin::factory() {
        password: Some(hash::make("admin123").await?),
        status: true,
    })
    .await?;

    let response = app
        .post(route("admin.session.store"))
        .form(form_fields(json!({ "email": admin.email, "password": "admin123" })))
        .await;

    response.assert_redirect_to(route("admin.dashboard.index"));

    assert_admin_authenticated_as(&response, &admin);

    Ok((admin, response))
}

/// The ID of the session a response left, as its session cookie carries it.
fn session_id(response: &TestResponse) -> Option<String> {
    response.cookie(&laravel::config().session.cookie)
}

// Landing Route

/// `it('should sign in an admin whose first permission names several routes')`.
async fn sign_in_on_the_first_permission_route(
    app: &Application,
    permissions: &[&str],
    landing: &str,
) -> laravel::Result<()> {
    let admin = admin_limited_to(permissions).await?;

    let response = app
        .post(route("admin.session.store"))
        .form(form_fields(json!({ "email": admin.email, "password": "admin123" })))
        .await;

    response.assert_redirect_to(route(landing));

    assert_admin_authenticated_as(&response, &admin);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_sign_in_an_admin_whose_first_permission_names_several_routes__dataset_catalog(
    app: Application,
) -> laravel::Result<()> {
    sign_in_on_the_first_permission_route(&app, &["catalog", "catalog.products"], "admin.catalog.products.index").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_sign_in_an_admin_whose_first_permission_names_several_routes__dataset_appearance(
    app: Application,
) -> laravel::Result<()> {
    sign_in_on_the_first_permission_route(
        &app,
        &["appearance", "appearance.themes"],
        "admin.appearance.themes.index",
    )
    .await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_sign_in_an_admin_whose_first_permission_names_several_routes__dataset_configuration(
    app: Application,
) -> laravel::Result<()> {
    sign_in_on_the_first_permission_route(&app, &["configuration"], "admin.configuration.index").await
}

/// `it('should sign in an admin on a section their role actually grants, not the one a parent
/// permission points at')`.
async fn sign_in_on_a_granted_section(app: &Application, permissions: &[&str], landing: &str) -> laravel::Result<()> {
    let admin = admin_limited_to(permissions).await?;

    app.post(route("admin.session.store"))
        .form(form_fields(json!({ "email": admin.email, "password": "admin123" })))
        .await
        .assert_redirect_to(route(landing));
    Ok(())
}

/// Dataset row `users, roles and taxes`.
#[allow(non_snake_case)]
#[laravel::test]
async fn should_sign_in_an_admin_on_a_section_their_role_actually_grants_not_the_one_a_parent_permission_points_at__dat_6bcd47e0(
    app: Application,
) -> laravel::Result<()> {
    sign_in_on_a_granted_section(
        &app,
        &[
            "settings",
            "settings.users",
            "settings.roles",
            "settings.taxes",
            "settings.taxes.tax_categories",
            "settings.taxes.tax_rates",
        ],
        "admin.settings.users.index",
    )
    .await
}

/// Dataset row `taxes and rates only`.
#[allow(non_snake_case)]
#[laravel::test]
async fn should_sign_in_an_admin_on_a_section_their_role_actually_grants_not_the_one_a_parent_permission_points_at__dat_fa49253a(
    app: Application,
) -> laravel::Result<()> {
    sign_in_on_a_granted_section(
        &app,
        &["settings", "settings.taxes", "settings.taxes.tax_rates"],
        "admin.settings.taxes.rates.index",
    )
    .await
}

#[laravel::test]
async fn should_fall_back_rather_than_fail_when_a_permission_has_nowhere_to_land(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin_limited_to(&["appearance.sections.create"]).await?;

    let response = app
        .post(route("admin.session.store"))
        .form(form_fields(json!({ "email": admin.email, "password": "admin123" })))
        .await;

    response.assert_redirect_to(route("admin.dashboard.index"));

    assert_admin_authenticated_as(&response, &admin);
    Ok(())
}

#[laravel::test]
async fn should_send_an_admin_who_can_see_the_dashboard_to_it(app: Application) -> laravel::Result<()> {
    let admin = admin_limited_to(&["dashboard"]).await?;

    let response = app
        .post(route("admin.session.store"))
        .form(form_fields(json!({ "email": admin.email, "password": "admin123" })))
        .await;

    response.assert_redirect_to(route("admin.dashboard.index"));

    assert_admin_authenticated_as(&response, &admin);
    Ok(())
}

// Logout

#[laravel::test]
async fn should_invalidate_the_session_and_regenerate_the_csrf_token_on_logout(
    app: Application,
) -> laravel::Result<()> {
    let (_admin, signed_in) = sign_in_through_form(&app).await?;

    let session_id_before = session_id(&signed_in);

    let token_before = signed_in.session("_token").cloned();

    assert!(signed_in.session(SESSION_KEY).is_some());

    let response = app
        .delete(route("admin.session.destroy"))
        .with_cookies_from(&signed_in)
        .await;

    response.assert_redirect_to(route("admin.session.create"));

    assert_admin_guest(&response);

    assert_ne!(session_id(&response), session_id_before, "the session ID is the same");
    assert_ne!(
        response.session("_token").cloned(),
        token_before,
        "the CSRF token is the same"
    );
    assert!(response.session(SESSION_KEY).is_none());
    Ok(())
}

#[laravel::test]
async fn should_treat_a_request_carrying_the_old_session_as_a_guest_after_logout(
    app: Application,
) -> laravel::Result<()> {
    let (_admin, signed_in) = sign_in_through_form(&app).await?;

    app.delete(route("admin.session.destroy"))
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to(route("admin.session.create"));

    // `app('auth')->forgetGuards()`: the next request resolves the admin from its session again,
    // and `withCookie` still sends the session cookie of the sign in.
    let response = app
        .get(route("admin.dashboard.index"))
        .with_cookies_from(&signed_in)
        .await;

    response.assert_redirect_to(route("admin.session.create"));

    assert_admin_guest(&response);
    Ok(())
}
