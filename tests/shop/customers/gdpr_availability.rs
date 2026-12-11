//! Port of `packages/Webkul/Shop/tests/Feature/Customers/GDPRAvailabilityTest.php`.

use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::shop::Shopper;
use crate::support::{route, set_config};

/// `beforeEach`: the shopper is signed in as a new customer.
async fn signed_in(app: &Application) -> laravel::Result<Shopper> {
    let shopper = Shopper::new(app);

    shopper.login_as_customer(None).await?;

    Ok(shopper)
}

// Feature Disabled

async fn should_not_expose_a_gdpr_page_while_the_feature_is_disabled(
    app: Application,
    route_name: &str,
) -> laravel::Result<()> {
    let shopper = signed_in(&app).await?;

    set_config(&[("general.gdpr.settings.enabled", json!(false))]).await?;

    shopper.send(shopper.get(route(route_name))).await.assert_not_found();
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_not_expose_a_gdpr_page_while_the_feature_is_disabled__dataset_data_request(
    app: Application,
) -> laravel::Result<()> {
    should_not_expose_a_gdpr_page_while_the_feature_is_disabled(app, "shop.customers.account.gdpr.index").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_not_expose_a_gdpr_page_while_the_feature_is_disabled__dataset_cookie_consent(
    app: Application,
) -> laravel::Result<()> {
    should_not_expose_a_gdpr_page_while_the_feature_is_disabled(app, "shop.customers.gdpr.cookie_consent").await
}

// Feature Enabled

async fn should_open_a_gdpr_page_while_the_feature_is_enabled(
    app: Application,
    route_name: &str,
) -> laravel::Result<()> {
    let shopper = signed_in(&app).await?;

    set_config(&[("general.gdpr.settings.enabled", json!(true))]).await?;

    shopper.send(shopper.get(route(route_name))).await.assert_ok();
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_open_a_gdpr_page_while_the_feature_is_enabled__dataset_data_request(
    app: Application,
) -> laravel::Result<()> {
    should_open_a_gdpr_page_while_the_feature_is_enabled(app, "shop.customers.account.gdpr.index").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_open_a_gdpr_page_while_the_feature_is_enabled__dataset_cookie_consent(
    app: Application,
) -> laravel::Result<()> {
    should_open_a_gdpr_page_while_the_feature_is_enabled(app, "shop.customers.gdpr.cookie_consent").await
}
