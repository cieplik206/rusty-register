//! Port of `packages/Webkul/Shop/tests/Feature/Customers/LoginThrottleTest.php`.

use app::models::customer::Customer;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::checkout::sign_in_through_the_form;
use crate::support::shop::Shopper;
use crate::support::{assert_customer_authenticated_as, assert_customer_guest};

/// `throttledCustomer($password)`: a customer who can sign in with the given password.
async fn throttled_customer(password: &str) -> laravel::Result<Customer> {
    create!(Customer::factory() {
        password: Some(laravel::hash::make(password).await?.into_string()),
        status: 1,
    })
    .await
}

// Login Throttle

#[laravel::test]
async fn should_let_a_customer_sign_in_as_often_as_they_like_while_the_password_is_right(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = throttled_customer("right-password-1").await?;

    for _attempt in 1..=10 {
        shopper.as_guest();

        let response = sign_in_through_the_form(&shopper, customer.email.as_deref(), "right-password-1").await;

        assert_customer_authenticated_as(&response, customer.id);
    }
    Ok(())
}

#[laravel::test]
async fn should_stop_answering_a_run_of_wrong_passwords(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = throttled_customer("right-password-1").await?;

    let mut response = None;

    for _attempt in 1..=8 {
        response = Some(sign_in_through_the_form(&shopper, customer.email.as_deref(), "definitely-wrong").await);
    }

    let response = response.ok_or_else(|| laravel::Error::msg("No sign-in was attempted."))?;

    response.assert_invalid(&["email"]);

    let message = response
        .session("errors.default.email.0")
        .and_then(|message| message.as_str())
        .unwrap_or_default()
        .to_owned();

    assert!(
        message.contains("Too many login attempts"),
        "expected [{message}] to contain [Too many login attempts]"
    );
    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_let_the_right_password_in_again_once_the_attempts_are_forgotten(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = throttled_customer("right-password-1").await?;

    for _attempt in 1..=3 {
        sign_in_through_the_form(&shopper, customer.email.as_deref(), "definitely-wrong").await;
    }

    let response = sign_in_through_the_form(&shopper, customer.email.as_deref(), "right-password-1").await;

    assert_customer_authenticated_as(&response, customer.id);
    Ok(())
}
