//! Port of `packages/Webkul/Shop/tests/Feature/Customers/CustomerAddressStateTest.php`.

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::route;
use crate::support::shop::Shopper;

async fn should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_address(
    app: Application,
    state: &str,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route("shop.customers.account.addresses.store"),
            shopper.storefront_address(json!({ "country": "IN", "state": state })),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["state"]);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_ad_65488ede(
    app: Application,
) -> laravel::Result<()> {
    should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_address(
        app, "CA",
    )
    .await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_ad_3ae97b89(
    app: Application,
) -> laravel::Result<()> {
    should_fail_the_validation_when_the_state_does_not_belong_to_the_selected_country_when_storing_the_customer_address(
        app, "XX",
    )
    .await
}

async fn should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_list(
    app: Application,
    country: &str,
    state: &str,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route("shop.customers.account.addresses.store"),
            shopper.storefront_address(json!({ "country": country, "state": state })),
        )
        .await
        .assert_redirect_to(route("shop.customers.account.addresses.index"));

    app.assert_database_has(
        "addresses",
        json!({ "customer_id": customer.id, "country": country, "state": state }),
    )
    .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_l_3d99a1d5(
    app: Application,
) -> laravel::Result<()> {
    should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_list(
        app, "US", "CA",
    )
    .await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_l_fbca8a2e(
    app: Application,
) -> laravel::Result<()> {
    should_store_the_customer_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_list(
        app,
        "GB",
        "Greater London",
    )
    .await
}
