//! Port of `packages/Webkul/Shop/tests/Feature/Customers/ChannelIsolationTest.php`.

use app::models::core::Channel;
use app::models::customer::Customer;
use app::support::routes;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;

use super::current_channel;
use crate::support::shop::Shopper;
use crate::support::{assert_customer_guest, route};

// Channel Isolation

#[laravel::test]
async fn should_redirect_a_logged_in_customer_to_their_assigned_channel_when_they_land_on_another_channel(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let channel = create!(Channel::factory() { hostname: "http://channel-b.test" }).await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route("shop.customers.account.profile.index")))
        .await
        .assert_redirect_to(format!(
            "http://channel-b.test{}",
            routes::path("shop.customers.account.profile.index", vec![])?
        ));
    Ok(())
}

#[laravel::test]
async fn should_sign_out_a_customer_of_another_channel_when_both_channels_share_a_hostname(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let channel = create!(Channel::factory() { hostname: current_channel().await?.hostname }).await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.profile.index")))
        .await;
    response.assert_redirect_to(route("shop.customer.session.index"));

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_answer_a_json_request_from_a_customer_of_another_channel_with_unauthorized_rather_than_a_redirect(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let channel = create!(Channel::factory() { hostname: current_channel().await?.hostname }).await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .get_json(route("shop.api.customers.account.wishlist.index"))
        .await;
    response.assert_unauthorized();

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn should_allow_a_logged_in_customer_whose_channel_matches_the_current_channel(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = create!(Customer::factory() { channel_id: current_channel().await?.id }).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route("shop.customers.account.profile.index")))
        .await
        .assert_ok();
    Ok(())
}

// Account Status

#[laravel::test]
async fn should_sign_out_a_customer_whose_account_was_deactivated_while_signed_in(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = create!(Customer::factory() { status: 0 }).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.profile.index")))
        .await;
    response
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("warning", trans("shop::app.customers.login-form.not-activated", &[]));

    assert_customer_guest(&response);
    Ok(())
}

#[laravel::test]
async fn verifying_an_account_does_not_transfer_order_ownership(app: Application) -> laravel::Result<()> {
    use app::customer::accounts::sync_new_registered_customer_information;
    use app::models::sales::Order;

    let _mail = laravel::mail::fake();
    let token = laravel::str::random(64);
    let account = create!(Customer::factory() { token: token.clone(), is_verified: false }).await?;
    let owner = Customer::factory().create().await?;
    let guest = create!(Order::factory() { customer_email: account.email.clone(), is_guest: true }).await?;
    let owned = create!(Order::factory() { customer_email: account.email.clone(), customer_id: owner.id }).await?;

    app.get(format!("/customer/verify-account/{token}"))
        .await
        .assert_redirect();
    assert!(Customer::find_or_fail(account.id).await?.is_verified);
    assert_eq!(Order::find_or_fail(guest.id).await?.customer_id, None);
    assert_eq!(Order::find_or_fail(owned.id).await?.customer_id, Some(owner.id));

    app.get(format!("/customer/verify-account/{token}"))
        .await
        .assert_redirect()
        .assert_session_present("warning");

    sync_new_registered_customer_information(&account).await?;
    assert_eq!(Order::find_or_fail(guest.id).await?.customer_id, None);
    assert_eq!(Order::find_or_fail(owned.id).await?.customer_id, Some(owner.id));
    Ok(())
}
