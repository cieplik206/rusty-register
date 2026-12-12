//! Port of `Admin/tests/Feature/Authentication/LoginTest.php`.

use app::models::user::Admin;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::{admin, admin_session, assert_admin_authenticated_as, assert_admin_guest, assert_see_text, route};

// Login Page

#[laravel::test]
async fn panel_dictionary_does_not_start_a_session(app: Application) {
    app.get(app::admin_ui::bootstrap_url("en"))
        .header("X-Requested-With", "XMLHttpRequest")
        .await
        .assert_ok()
        .assert_json_path("locale", "en")
        .assert_header_missing("set-cookie");
}

#[laravel::test]
async fn should_return_the_admin_login_page(app: Application) -> laravel::Result<()> {
    let response = app.get(route("admin.session.create")).await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.users.sessions.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_redirect_to_dashboard_if_already_authenticated(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get(route("admin.session.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.dashboard.index"));
    Ok(())
}

// Login

#[laravel::test]
async fn should_login_with_valid_credentials(app: Application) -> laravel::Result<()> {
    let admin = create!(Admin::factory() {
        password: Some(laravel::hash::make("admin123").await?),
        status: true,
    })
    .await?;

    let response = app
        .post(route("admin.session.store"))
        .json(json!({ "email": admin.email, "password": "admin123" }))
        .await;

    response.assert_redirect_to(route("admin.dashboard.index"));
    assert_admin_authenticated_as(&response, &admin);
    Ok(())
}

#[laravel::test]
async fn should_not_login_with_a_wrong_password(app: Application) -> laravel::Result<()> {
    let admin = create!(Admin::factory() {
        password: Some(laravel::hash::make("admin123").await?),
    })
    .await?;

    let response = app
        .post(route("admin.session.store"))
        .json(json!({ "email": admin.email, "password": "wrong-password" }))
        .await;

    response
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.settings.users.login-error", &[]));
    assert_admin_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_not_login_with_an_email_no_admin_has(app: Application) -> laravel::Result<()> {
    let email = "no-admin-has-this@example.org";

    let response = app
        .post(route("admin.session.store"))
        .json(json!({ "email": email, "password": "admin123" }))
        .await;

    response
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.settings.users.login-error", &[]));
    assert_admin_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_email_or_password_is_missing(app: Application) -> laravel::Result<()> {
    let response = app.post(route("admin.session.store")).json(json!({})).await;

    response.assert_unprocessable().assert_invalid(&["email", "password"]);
    assert_admin_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_not_login_when_admin_account_is_inactive(app: Application) -> laravel::Result<()> {
    let admin = create!(Admin::factory() {
        password: Some(laravel::hash::make("admin123").await?),
        status: false,
    })
    .await?;

    let response = app
        .post(route("admin.session.store"))
        .json(json!({ "email": admin.email, "password": "admin123" }))
        .await;

    response
        .assert_redirect_to(route("admin.session.create"))
        .assert_session_has("warning", trans("admin::app.settings.users.activate-warning", &[]));
    assert_admin_guest(&response);
    Ok(())
}

// Logout

#[laravel::test]
async fn should_logout_the_admin(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    let response = app
        .delete(route("admin.session.destroy"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_redirect_to(route("admin.session.create"));
    assert_admin_guest(&response);
    Ok(())
}
