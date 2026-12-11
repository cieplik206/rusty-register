//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CartAddressRequestTest.php`.

use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_simple_product;
use crate::support::route;
use crate::support::shop::Shopper;

/// `beforeEach`: a simple product in the shopper's cart.
async fn shopper_with_a_cart(app: &Application) -> laravel::Result<Shopper> {
    let shopper = Shopper::new(app);

    shopper
        .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
        .await;

    Ok(shopper)
}

#[laravel::test]
async fn should_fail_the_validation_when_the_billing_state_belongs_to_another_country(
    app: Application,
) -> laravel::Result<()> {
    let shopper = shopper_with_a_cart(&app).await?;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": shopper.storefront_address(json!({
                    "country": "IN",
                    "state": "CA",
                    "use_for_shipping": true,
                })),
            }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[(
            "billing.state",
            &trans("validation.in", &[("attribute", "billing.state")]),
        )]);
    Ok(())
}

#[laravel::test]
async fn should_fail_the_validation_when_the_shipping_state_belongs_to_another_country(
    app: Application,
) -> laravel::Result<()> {
    let shopper = shopper_with_a_cart(&app).await?;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": shopper.storefront_address(json!({
                    "country": "US",
                    "state": "CA",
                    "use_for_shipping": false,
                })),
                "shipping": shopper.storefront_address(json!({
                    "country": "IN",
                    "state": "CA",
                })),
            }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["shipping.state"])
        .assert_valid(&["billing.state"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_the_validation_when_the_state_is_not_in_the_state_list_of_the_selected_country(
    app: Application,
) -> laravel::Result<()> {
    let shopper = shopper_with_a_cart(&app).await?;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": shopper.storefront_address(json!({
                    "country": "IN",
                    "state": "XX",
                    "use_for_shipping": true,
                })),
            }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["billing.state"]);
    Ok(())
}

/// `it('should store the address when the state belongs to the selected country or the country
/// has no state list')`, for one row of its dataset.
async fn stores_the_address(app: &Application, country: &str, state: &str) -> laravel::Result<()> {
    let shopper = shopper_with_a_cart(app).await?;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": shopper.storefront_address(json!({
                    "country": country,
                    "state": state,
                    "use_for_shipping": true,
                })),
            }),
        )
        .await
        .assert_ok();

    app.assert_database_has(
        "addresses",
        json!({ "address_type": "cart_billing", "country": country, "state": state }),
    )
    .await;
    Ok(())
}

/// Dataset row "state from the country list".
#[allow(non_snake_case)]
#[laravel::test]
async fn should_store_the_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_list__data_65a57996(
    app: Application,
) -> laravel::Result<()> {
    stores_the_address(&app, "US", "CA").await
}

/// Dataset row "free-form state for a country without a list".
#[allow(non_snake_case)]
#[laravel::test]
async fn should_store_the_address_when_the_state_belongs_to_the_selected_country_or_the_country_has_no_state_list__data_fc674b57(
    app: Application,
) -> laravel::Result<()> {
    stores_the_address(&app, "GB", "Greater London").await
}
