//! Port of `packages/Webkul/Shop/tests/Feature/Customers/SocialLoginTest.php`.

use app::models::customer::Customer;
use app::models::social_login::CustomerSocialAccount;
use app::social_login::{SocialUser, Socialite};
use app::support::faker::safe_email;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::current_channel;
use crate::support::shop::Shopper;
use crate::support::{assert_customer_authenticated_as, assert_customer_guest, fake, route, route_with, set_config};

/// `setGoogleLogin($enabled)`: turn signing in with Google on or off for the current channel.
async fn set_google_login(enabled: bool) -> laravel::Result<()> {
    set_config(&[(
        "customer.settings.social_login.enable_google",
        json!(if enabled { "1" } else { "0" }),
    )])
    .await
}

/// `googleIdentifies($id, $email)`: Google identifies the returning visitor as the given account.
fn google_identifies(app: &Application, id: &str, email: &str) {
    app.swap(Socialite::fake(SocialUser {
        id: id.to_owned(),
        name: "Social Customer".to_owned(),
        email: email.to_owned(),
    }));
}

// Providers

async fn should_refuse_a_social_login_through_a_provider_the_store_has_not_enabled(
    app: Application,
    provider: &str,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_google_login(false).await?;

    shopper
        .send(shopper.get(route_with("customer.social_login.index", vec![provider.into()])))
        .await
        .assert_not_found();

    let response = shopper
        .send(shopper.get(route_with("customer.social_login.callback", vec![provider.into()])))
        .await;
    response.assert_not_found();

    assert_customer_guest(&response);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_social_login_through_a_provider_the_store_has_not_enabled__dataset_a_disabled_provider(
    app: Application,
) -> laravel::Result<()> {
    should_refuse_a_social_login_through_a_provider_the_store_has_not_enabled(app, "google").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_social_login_through_a_provider_the_store_has_not_enabled__dataset_an_unknown_provider(
    app: Application,
) -> laravel::Result<()> {
    should_refuse_a_social_login_through_a_provider_the_store_has_not_enabled(app, "myspace").await
}

// Callback

#[laravel::test]
async fn should_not_sign_a_social_identity_into_an_existing_customer_who_holds_its_email(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_google_login(true).await?;

    let customer = create!(Customer::factory() { channel_id: current_channel().await?.id }).await?;

    google_identifies(&app, "google-attacker", customer.email.as_deref().unwrap_or_default());

    let response = shopper
        .send(shopper.get(route_with("customer.social_login.callback", vec!["google".into()])))
        .await;
    response
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has(
            "error",
            trans("shop::app.customers.login-form.social-account-exists", &[]),
        );

    assert_customer_guest(&response);

    app.assert_database_missing("customer_social_accounts", json!({ "customer_id": customer.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_create_a_customer_of_the_current_channel_for_a_new_social_identity(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_google_login(true).await?;

    let email = fake(safe_email);

    google_identifies(&app, "google-new", &email);

    let response = shopper
        .send(shopper.get(route_with("customer.social_login.callback", vec!["google".into()])))
        .await;
    response.assert_redirect_to(route("shop.customers.account.profile.index"));

    let customer = Customer::query()
        .filter(Customer::email.eq(Some(email.clone())))
        .first_or_fail()
        .await?;

    assert_eq!(customer.channel_id, Some(current_channel().await?.id));

    assert_customer_authenticated_as(&response, customer.id);

    app.assert_database_has(
        "customer_social_accounts",
        json!({
            "customer_id": customer.id,
            "provider_name": "google",
            "provider_id": "google-new",
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_not_sign_in_an_inactive_customer_through_a_linked_social_identity(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_google_login(true).await?;

    let customer = create!(Customer::factory() {
        channel_id: current_channel().await?.id,
        status: 0,
    })
    .await?;

    create!(CustomerSocialAccount {
        customer_id: customer.id,
        provider_name: "google",
        provider_id: "google-linked",
    })
    .await?;

    google_identifies(&app, "google-linked", customer.email.as_deref().unwrap_or_default());

    let response = shopper
        .send(shopper.get(route_with("customer.social_login.callback", vec!["google".into()])))
        .await;
    response
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("warning", trans("shop::app.customers.login-form.not-activated", &[]));

    assert_customer_guest(&response);
    Ok(())
}
