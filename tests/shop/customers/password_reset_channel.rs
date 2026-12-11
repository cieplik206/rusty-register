//! Port of `packages/Webkul/Shop/tests/Feature/Customers/PasswordResetChannelTest.php`.

use app::customer::passwords::create_token;
use app::models::core::Channel;
use app::models::customer::Customer;
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use super::current_channel;
use crate::checkout::sign_in_through_the_form;
use crate::support::shop::Shopper;
use crate::support::{assert_customer_authenticated_as, route};

/// `customerOnAnotherChannel($password)`: a customer registered against a channel other than the
/// one the storefront is serving.
async fn customer_on_another_channel(password: &str) -> laravel::Result<Customer> {
    let channel = Channel::factory().create().await?;

    create!(Customer::factory() {
        password: Some(laravel::hash::make(password).await?.into_string()),
        status: 1,
        channel_id: channel.id,
    })
    .await
}

/// `post(route('shop.customers.reset_password.store'), [...])`.
async fn reset_password(shopper: &Shopper, token: &str, email: Option<&str>, password: &str) -> TestResponse {
    shopper
        .send(shopper.post(route("shop.customers.reset_password.store")).form(json!({
            "token": token,
            "email": email,
            "password": password,
            "password_confirmation": password,
        })))
        .await
}

/// `Hash::check($password, $customer->fresh()->password)`.
async fn password_matches(customer: &Customer, password: &str) -> laravel::Result<bool> {
    let hash = Customer::find_or_fail(customer.id).await?.password.unwrap_or_default();

    Ok(laravel::hash::check(password, hash).await)
}

// Password Reset Channel Scope

#[laravel::test]
async fn should_not_issue_a_reset_link_to_a_customer_of_another_channel(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_on_another_channel("right-password-1").await?;

    shopper
        .send(
            shopper
                .post(route("shop.customers.forgot_password.store"))
                .form(json!({ "email": customer.email })),
        )
        .await;

    assert_eq!(
        db::table("customer_password_resets")
            .filter(col("email").eq(customer.email.clone()))
            .count()
            .await?,
        0
    );
    Ok(())
}

#[laravel::test]
async fn should_not_reset_the_password_of_a_customer_of_another_channel(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_on_another_channel("right-password-1").await?;

    let token = create_token(&customer).await?;

    reset_password(&shopper, &token, customer.email.as_deref(), "new-password-1").await;

    assert!(password_matches(&customer, "right-password-1").await?);
    Ok(())
}

#[laravel::test]
async fn should_reset_the_password_of_a_customer_of_the_current_channel_and_let_them_sign_in(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = create!(Customer::factory() {
        password: Some(laravel::hash::make("right-password-1").await?.into_string()),
        status: 1,
        channel_id: current_channel().await?.id,
    })
    .await?;

    let token = create_token(&customer).await?;

    reset_password(&shopper, &token, customer.email.as_deref(), "new-password-1").await;

    assert!(password_matches(&customer, "new-password-1").await?);

    shopper.as_guest();

    let response = sign_in_through_the_form(&shopper, customer.email.as_deref(), "new-password-1").await;

    assert_customer_authenticated_as(&response, customer.id);
    Ok(())
}
