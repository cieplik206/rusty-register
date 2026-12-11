//! Port of `packages/Webkul/Admin/tests/Feature/Customers/CustomerAddressStateTest.php`.

use app::models::customer::Customer;
use app::support::faker::{e164_phone_number, safe_email};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{admin_session, fake, login_as_admin, route_with};

/// `$this->address`: an address in the country and state, the rest of it made up.
fn address(country: &str, state: &str) -> Value {
    let (first_name, last_name, email, street, city, phone) = fake(|fake| {
        (
            fake.first_name(),
            fake.last_name(),
            safe_email(fake),
            fake.street_address(),
            fake.city(),
            e164_phone_number(fake),
        )
    });

    json!({
        "first_name": first_name,
        "last_name": last_name,
        "email": email,
        "address": [street],
        "city": city,
        "country": country,
        "state": state,
        "postcode": "110001",
        "phone": phone,
    })
}

async fn should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country(
    app: Application,
    state: &str,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    app.post(route_with(
        "admin.customers.customers.addresses.store",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(address("IN", state))
    .await
    .assert_invalid(&["state"])
    .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_ad_65488ede(
    app: Application,
) -> laravel::Result<()> {
    should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country(app, "CA").await
}

#[laravel::test]
async fn should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_ad_3ae97b89(
    app: Application,
) -> laravel::Result<()> {
    should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country(app, "XX").await
}

async fn should_store_the_customer_address_when_the_state_belongs_to_the_selected_country(
    app: Application,
    country: &str,
    state: &str,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    app.post(route_with(
        "admin.customers.customers.addresses.store",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(address(country, state))
    .await
    .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_l_3d99a1d5(
    app: Application,
) -> laravel::Result<()> {
    should_store_the_customer_address_when_the_state_belongs_to_the_selected_country(app, "US", "CA").await
}

#[laravel::test]
async fn should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_l_fbca8a2e(
    app: Application,
) -> laravel::Result<()> {
    should_store_the_customer_address_when_the_state_belongs_to_the_selected_country(app, "GB", "Greater London").await
}
