//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CartRuleShippingDiscountTest.php`.

use app::models::tax::{TaxCategory, TaxMap, TaxRate};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{dec, selected_shipping_rate};
use crate::support::product::{create_simple_product, decimal};
use crate::support::shop::{Shopper, create_cart_rule_for_pricing};
use crate::support::{merge, route, set_config};

/// `cartShippedWith($shippingMethod)`: one unit of a product in the cart, shipped to the default
/// storefront address with the shipping method, and the cart the shipping step left behind.
async fn cart_shipped_with(shopper: &Shopper, shipping_method: &str) -> laravel::Result<TestResponse> {
    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await.assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": merge(shopper.storefront_address(json!({})), json!({ "use_for_shipping": true })),
            }),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": shipping_method }),
        )
        .await
        .assert_ok();

    let response = shopper.get_json(route("shop.api.checkout.cart.index")).await;
    response.assert_ok();

    Ok(response)
}

/// `taxShippingToUs($rate)`: shipping to the US taxed at the rate.
async fn tax_shipping_to_us(rate: f64) -> laravel::Result<()> {
    let tax_rate = create!(TaxRate::factory() {
        country: "US",
        state: "",
        zip_code: Some("*".to_owned()),
        tax_rate: decimal(rate),
    })
    .await?;

    let tax_category = TaxCategory::factory().create().await?;

    create!(TaxMap::factory() {
        tax_category_id: tax_category.id,
        tax_rate_id: tax_rate.id,
    })
    .await?;

    set_config(&[("sales.taxes.categories.shipping", json!(tax_category.id))]).await
}

// Shipping Discount

/// `it('should keep the discount of a cart rule that applies to shipping')`, for one row of its
/// dataset.
async fn keeps_the_shipping_discount(
    app: &Application,
    taxed_shipping: bool,
    expected_tax: f64,
) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    if taxed_shipping {
        tax_shipping_to_us(10.0).await?;
    }

    create_cart_rule_for_pricing(
        json!({
            "action_type": "by_percent",
            "discount_amount": 50,
            "apply_to_shipping": 1,
            "free_shipping": 0,
        }),
        &[1, 2, 3],
    )
    .await?;

    let response = cart_shipped_with(&shopper, "flatrate_flatrate").await?;

    app.assert_database_has(
        "cart_shipping_rates",
        json!({
            "cart_id": response.json()["data"]["id"],
            "method": "flatrate_flatrate",
            "discount_amount": 5,
            "base_discount_amount": 5,
        }),
    )
    .await;

    assert_eq!(dec(&selected_shipping_rate(&shopper).await?.tax_amount), expected_tax);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_keep_the_discount_of_a_cart_rule_that_applies_to_shipping__dataset_untaxed_shipping(
    app: Application,
) -> laravel::Result<()> {
    keeps_the_shipping_discount(&app, false, 0.0).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_keep_the_discount_of_a_cart_rule_that_applies_to_shipping__dataset_taxed_shipping(
    app: Application,
) -> laravel::Result<()> {
    keeps_the_shipping_discount(&app, true, 0.5).await
}

/// `it('should leave no shipping discount once a cart rule makes shipping free')`, for one row of
/// its dataset.
async fn leaves_no_shipping_discount(app: &Application, taxed_shipping: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    if taxed_shipping {
        tax_shipping_to_us(10.0).await?;
    }

    create_cart_rule_for_pricing(
        json!({
            "action_type": "by_percent",
            "discount_amount": 50,
            "apply_to_shipping": 1,
            "free_shipping": 1,
        }),
        &[1, 2, 3],
    )
    .await?;

    let response = cart_shipped_with(&shopper, "flatrate_flatrate").await?;

    app.assert_database_has(
        "cart_shipping_rates",
        json!({
            "cart_id": response.json()["data"]["id"],
            "method": "flatrate_flatrate",
            "price": 0,
            "discount_amount": 0,
            "base_discount_amount": 0,
        }),
    )
    .await;

    assert_eq!(dec(&selected_shipping_rate(&shopper).await?.tax_amount), 0.0);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_leave_no_shipping_discount_once_a_cart_rule_makes_shipping_free__dataset_untaxed_shipping(
    app: Application,
) -> laravel::Result<()> {
    leaves_no_shipping_discount(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_leave_no_shipping_discount_once_a_cart_rule_makes_shipping_free__dataset_taxed_shipping(
    app: Application,
) -> laravel::Result<()> {
    leaves_no_shipping_discount(&app, true).await
}
