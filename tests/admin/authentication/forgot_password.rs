//! Port of `packages/Webkul/Admin/tests/Feature/Authentication/ForgotPasswordTest.php`.

use app::admin::mail::ResetPasswordNotification;
use app::models::user::Admin;
use app::support::translator::trans;
use laravel::notification;
use laravel::testing::prelude::*;

use super::app_with_connection_refused_mail_server;
use crate::support::{admin_session, form_fields, login_as_admin, route};

// Forgot Password Page

#[laravel::test]
async fn should_return_the_forgot_password_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.forget_password.create")).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_redirect_an_authenticated_admin_away_from_the_forgot_password_page(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.forget_password.create"))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.dashboard.index"));
    Ok(())
}

// Send Reset Link

#[laravel::test]
async fn should_send_the_reset_password_link_to_the_admin_who_asked_for_it(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();

    let admin = Admin::factory().create().await?;

    app.post(route("admin.forget_password.store"))
        .json(json!({ "email": admin.email }))
        .await
        .assert_redirect_to(route("admin.forget_password.create"))
        .assert_session_has(
            "success",
            trans("admin::app.users.forget-password.create.reset-link-sent", &[]),
        );

    app.assert_database_has("admin_password_resets", json!({ "email": admin.email }))
        .await;

    notifications.assert_sent_to::<ResetPasswordNotification>(&admin);

    // `Notification::assertCount(1)`: the fake counts notifications by type.
    notifications.assert_sent_times::<ResetPasswordNotification>(1);
    Ok(())
}

#[laravel::test]
async fn should_send_nothing_for_an_email_no_admin_has(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();

    let email = format!("{}@example.org", laravel::str::random(16).to_lowercase());

    app.post(route("admin.forget_password.store"))
        .json(json!({ "email": email }))
        .await
        .assert_redirect_to(route("admin.forget_password.create"))
        .assert_session_present("success")
        .assert_valid(&[]);

    app.assert_database_missing("admin_password_resets", json!({ "email": email }))
        .await;

    notifications.assert_nothing_sent();
    Ok(())
}

#[laravel::test]
async fn should_send_nothing_when_the_email_is_missing(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();

    app.post(route("admin.forget_password.store"))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    notifications.assert_nothing_sent();
    Ok(())
}

// A Mail Server That Cannot Be Reached

#[laravel::test(app = app_with_connection_refused_mail_server)]
async fn should_not_show_the_admin_what_the_mail_server_said_when_it_cannot_be_reached(
    app: Application,
) -> laravel::Result<()> {
    let admin = Admin::factory().create().await?;

    let response = app
        .post(route("admin.forget_password.store"))
        .form(form_fields(json!({ "email": admin.email })))
        .await;

    response.assert_redirect();

    let error = response
        .session("error")
        .and_then(|error| error.as_str())
        .unwrap_or_default()
        .to_owned();

    assert_eq!(
        error,
        trans("admin::app.users.forget-password.create.reset-link-failed", &[])
    );
    assert!(
        !error.contains("2525"),
        "the error shows the mail server's port: {error}"
    );
    assert!(
        !error.contains("127.0.0.1"),
        "the error shows the mail server's host: {error}"
    );
    Ok(())
}
