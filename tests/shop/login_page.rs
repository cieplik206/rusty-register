//! Port of `packages/Webkul/Shop/tests/Feature/LoginPageTest.php`.

use app::models::customer::Customer;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::shop::Shopper;
use crate::support::{
    assert_customer_authenticated_as, assert_customer_guest, assert_see_text, fake, form_fields, route, set_config,
};

/// `customerWithPassword($password)`: a customer who can sign in with the password.
async fn customer_with_password(password: &str) -> laravel::Result<Customer> {
    create!(Customer::factory() {
        password: Some(laravel::hash::make(password).await?.into_string()),
    })
    .await
}

/// The credentials form `post(route('shop.customer.session.create'), [...])` sends.
fn credentials(email: &str, password: &str) -> Vec<(String, String)> {
    form_fields(json!({ "email": email, "password": password }))
}

// Login Page

#[laravel::test]
async fn should_return_the_customer_login_page(app: Application) -> laravel::Result<()> {
    let response = app.get(route("shop.customer.session.index")).await;

    response.assert_ok();
    assert_see_text(&response, &trans("shop::app.customers.login-form.page-title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_send_a_signed_in_customer_from_the_login_page_to_the_home_page(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(route("shop.customer.session.index")))
        .await
        .assert_redirect_to(route("shop.home.index"));
    Ok(())
}

// Login

#[laravel::test]
async fn should_login_a_customer_with_valid_credentials(app: Application) -> laravel::Result<()> {
    let customer = customer_with_password("admin123").await?;

    let response = app
        .post(route("shop.customer.session.create"))
        .form(credentials(customer.email.as_deref().unwrap_or_default(), "admin123"))
        .await;

    response
        .assert_redirect_to(route("shop.home.index"))
        .assert_session_missing("error");

    assert_customer_authenticated_as(&response, customer.id);
    Ok(())
}

#[laravel::test]
async fn should_land_on_the_account_page_after_login_when_the_store_is_set_up_that_way(
    app: Application,
) -> laravel::Result<()> {
    set_config(&[("customer.settings.login_options.redirected_to_page", json!("account"))]).await?;

    let customer = customer_with_password("admin123").await?;

    app.post(route("shop.customer.session.create"))
        .form(credentials(customer.email.as_deref().unwrap_or_default(), "admin123"))
        .await
        .assert_redirect_to(route("shop.customers.account.profile.index"));
    Ok(())
}

#[laravel::test]
async fn should_prefer_the_page_the_customer_was_turned_away_from_over_the_configured_landing_page(
    app: Application,
) -> laravel::Result<()> {
    set_config(&[("customer.settings.login_options.redirected_to_page", json!("account"))]).await?;

    let customer = customer_with_password("admin123").await?;

    // `withSession(['shop.url.intended' => ...])` puts the dotted key as a nested array.
    app.post(route("shop.customer.session.create"))
        .with_session(json!({ "shop": { "url": { "intended": route("shop.checkout.onepage.index") } } }))
        .form(credentials(customer.email.as_deref().unwrap_or_default(), "admin123"))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.index"))
        .assert_session_missing("shop.url.intended");
    Ok(())
}

#[laravel::test]
async fn should_fail_login_with_invalid_email(app: Application) -> laravel::Result<()> {
    customer_with_password("admin123").await?;

    let response = app
        .post(route("shop.customer.session.create"))
        .form(credentials("wrong@email.com", "admin123"))
        .await;

    response
        .assert_redirect_to(route("shop.home.index"))
        .assert_session_has(
            "error",
            trans("shop::app.customers.login-form.invalid-credentials", &[]),
        );

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_fail_login_with_invalid_password(app: Application) -> laravel::Result<()> {
    let customer = customer_with_password("admin123").await?;

    let response = app
        .post(route("shop.customer.session.create"))
        .form(credentials(
            customer.email.as_deref().unwrap_or_default(),
            "WRONG_PASSWORD",
        ))
        .await;

    response
        .assert_redirect_to(route("shop.home.index"))
        .assert_session_has(
            "error",
            trans("shop::app.customers.login-form.invalid-credentials", &[]),
        );

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_not_sign_in_a_customer_whose_account_is_deactivated(app: Application) -> laravel::Result<()> {
    let customer = create!(Customer::factory() {
        password: Some(laravel::hash::make("admin123").await?.into_string()),
        status: 0,
    })
    .await?;

    let response = app
        .post(route("shop.customer.session.create"))
        .form(credentials(customer.email.as_deref().unwrap_or_default(), "admin123"))
        .await;

    response
        .assert_redirect()
        .assert_session_has("warning", trans("shop::app.customers.login-form.not-activated", &[]));

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_not_sign_in_a_customer_who_has_not_verified_their_email_yet(app: Application) -> laravel::Result<()> {
    let customer = create!(Customer::factory() {
        password: Some(laravel::hash::make("admin123").await?.into_string()),
        is_verified: false,
    })
    .await?;

    let response = app
        .post(route("shop.customer.session.create"))
        .form(credentials(customer.email.as_deref().unwrap_or_default(), "admin123"))
        .await;

    response
        .assert_redirect()
        .assert_session_has("info", trans("shop::app.customers.login-form.verify-first", &[]))
        .assert_cookie("enable-resend", "true");

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_credentials_are_missing(app: Application) -> laravel::Result<()> {
    app.post(route("shop.customer.session.create"))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"])
        .assert_invalid(&["password"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_with_invalid_email_format(app: Application) -> laravel::Result<()> {
    app.post(route("shop.customer.session.create"))
        .json(json!({ "email": "not-an-email", "password": "admin123" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_password_is_too_short(app: Application) -> laravel::Result<()> {
    app.post(route("shop.customer.session.create"))
        .json(json!({ "email": fake(|fake| fake.email()), "password": "shop" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password"]);
    Ok(())
}

// Logout

#[laravel::test]
async fn should_sign_the_customer_out_and_destroy_the_whole_session(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    let response = shopper
        .send(
            shopper
                .delete(route("shop.customer.session.destroy"))
                .with_session(json!({ "probe": "still-here" })),
        )
        .await;

    response
        .assert_redirect_to(route("shop.home.index"))
        .assert_session_missing("probe");

    assert_customer_guest(&response);
    Ok(())
}
