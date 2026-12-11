//! Port of `packages/Webkul/Shop/tests/Feature/RegistrationPageTest.php`.

use app::admin::mail::customer::RegistrationNotification as AdminRegistrationNotification;
use app::shop::mail::customer::{
    EmailVerificationNotification, RegistrationNotification as ShopRegistrationNotification,
};
use app::support::faker::safe_email;
use app::support::translator::trans;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::{assert_see_text, fake, form_fields, route, set_config};

/// The sign up form of a new customer, `fake()` names and email with the password `admin123`.
fn sign_up_form() -> Vec<(String, String)> {
    let (first_name, last_name, email) = fake(|fake| (fake.first_name(), fake.last_name(), safe_email(fake)));

    form_fields(json!({
        "first_name": first_name,
        "last_name": last_name,
        "email": email,
        "password": "admin123",
        "password_confirmation": "admin123",
    }))
}

// Registration Page

#[laravel::test]
async fn should_return_the_customer_registration_page(app: Application) -> laravel::Result<()> {
    let response = app.get(route("shop.customers.register.index")).await;

    response.assert_ok();
    assert_see_text(&response, &trans("shop::app.customers.signup-form.page-title", &[]));
    Ok(())
}

// Register

#[laravel::test]
async fn should_register_a_new_customer(app: Application) -> laravel::Result<()> {
    set_config(&[("customer.settings.email.verification", json!(0))]).await?;

    app.post(route("shop.customers.register.store"))
        .form(sign_up_form())
        .await
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("success", trans("shop::app.customers.signup-form.success", &[]));
    Ok(())
}

#[laravel::test]
async fn should_register_a_customer_and_send_verification_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    set_config(&[("customer.settings.email.verification", json!(1))]).await?;

    app.post(route("shop.customers.register.store"))
        .form(sign_up_form())
        .await
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("success", trans("shop::app.customers.signup-form.success-verify", &[]));

    mail.assert_queued::<EmailVerificationNotification>();
    Ok(())
}

#[laravel::test]
async fn should_register_and_send_notification_to_customer_and_admin(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    set_config(&[
        (
            "emails.general.notifications.emails.general.notifications.registration",
            json!(1),
        ),
        (
            "emails.general.notifications.emails.general.notifications.customer_registration_confirmation_mail_to_admin",
            json!(1),
        ),
        ("customer.settings.email.verification", json!(0)),
    ])
    .await?;

    app.post(route("shop.customers.register.store"))
        .form(sign_up_form())
        .await
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("success", trans("shop::app.customers.signup-form.success", &[]));

    mail.assert_queued::<AdminRegistrationNotification>();

    mail.assert_queued::<ShopRegistrationNotification>();
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_register(app: Application) -> laravel::Result<()> {
    app.post(route("shop.customers.register.store"))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["last_name"])
        .assert_invalid(&["email"])
        .assert_invalid(&["password"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_with_invalid_email_on_register(app: Application) -> laravel::Result<()> {
    app.post(route("shop.customers.register.store"))
        .json(json!({ "email": "invalid.email.com" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_password_is_too_short_on_register(app: Application) -> laravel::Result<()> {
    app.post(route("shop.customers.register.store"))
        .json(json!({ "password": "shop" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password"]);
    Ok(())
}
