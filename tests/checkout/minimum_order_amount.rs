//! Port of `packages/Webkul/Checkout/tests/Feature/MinimumOrderAmountTest.php`.

use app::checkout::cart::{Cart, CartSession};
use app::models::checkout::Cart as CartModel;
use app::support::core;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::decimal;
use crate::support::{assert_price, set_config};

/// `cartUnderMinimumOrderFlags($includeTax, $includeDiscount)`: a cart totalling 100.00 with
/// 10.00 of tax and a 5.00 discount, under the two minimum-order flags, held by the facade.
async fn cart_under_minimum_order_flags(include_tax: bool, include_discount: bool) -> laravel::Result<Cart> {
    set_config(&[
        ("sales.order_settings.minimum_order.enable", json!(1)),
        ("sales.order_settings.minimum_order.minimum_order_amount", json!(90)),
        (
            "sales.order_settings.minimum_order.include_tax_to_amount",
            json!(i32::from(include_tax)),
        ),
        (
            "sales.order_settings.minimum_order.include_discount_amount",
            json!(i32::from(include_discount)),
        ),
    ])
    .await?;

    let cart = create!(CartModel::factory() {
        sub_total: decimal(100.0),
        base_sub_total: decimal(100.0),
        tax_total: decimal(10.0),
        base_tax_total: decimal(10.0),
        discount_amount: decimal(5.0),
        base_discount_amount: decimal(5.0),
        grand_total: decimal(105.0),
        base_grand_total: decimal(105.0),
    })
    .await?;

    let facade = Cart::new(CartSession::default(), None);

    facade.set_cart(cart).await?;

    Ok(facade)
}

/// `it('should measure the configured amount for each combination of the two flags')`.
async fn assert_measured_amount(include_tax: bool, include_discount: bool, expected: f64) -> laravel::Result<()> {
    let cart = cart_under_minimum_order_flags(include_tax, include_discount).await?;

    assert_price(expected, cart.get_order_amount().await?, None);

    Ok(())
}

/// `it('should clear a minimum of 90 only where the measured amount reaches it')`.
async fn assert_clears_minimum(include_tax: bool, include_discount: bool, clears: bool) -> laravel::Result<()> {
    let cart = cart_under_minimum_order_flags(include_tax, include_discount).await?;

    assert_eq!(cart.have_minimum_order_amount().await?, clears);

    Ok(())
}

// The Amount The Minimum Order Rule Is Measured Against

#[allow(non_snake_case)]
#[laravel::test]
async fn should_measure_the_configured_amount_for_each_combination_of_the_two_flags__dataset_neither_flag_the_subtotal_alone(
    _app: Application,
) -> laravel::Result<()> {
    assert_measured_amount(false, false, 100.0).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_measure_the_configured_amount_for_each_combination_of_the_two_flags__dataset_tax_included_the_subtotal_plus_tax(
    _app: Application,
) -> laravel::Result<()> {
    assert_measured_amount(true, false, 110.0).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_measure_the_configured_amount_for_each_combination_of_the_two_flags__dataset_discount_included_the_subt_5642e3e2(
    _app: Application,
) -> laravel::Result<()> {
    assert_measured_amount(false, true, 95.0).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_measure_the_configured_amount_for_each_combination_of_the_two_flags__dataset_both_flags_the_subtotal_le_dc2c09cf(
    _app: Application,
) -> laravel::Result<()> {
    assert_measured_amount(true, true, 95.0).await
}

// Whether The Cart Clears The Minimum

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_a_minimum_of_90_only_where_the_measured_amount_reaches_it__dataset_neither_flag(
    _app: Application,
) -> laravel::Result<()> {
    assert_clears_minimum(false, false, true).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_a_minimum_of_90_only_where_the_measured_amount_reaches_it__dataset_tax_included(
    _app: Application,
) -> laravel::Result<()> {
    assert_clears_minimum(true, false, true).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_a_minimum_of_90_only_where_the_measured_amount_reaches_it__dataset_discount_included(
    _app: Application,
) -> laravel::Result<()> {
    assert_clears_minimum(false, true, true).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_clear_a_minimum_of_90_only_where_the_measured_amount_reaches_it__dataset_both_flags(
    _app: Application,
) -> laravel::Result<()> {
    assert_clears_minimum(true, true, true).await
}

#[laravel::test]
async fn should_ignore_the_minimum_entirely_while_the_rule_is_switched_off(_app: Application) -> laravel::Result<()> {
    let cart = cart_under_minimum_order_flags(false, true).await?;

    set_config(&[("sales.order_settings.minimum_order.enable", json!(0))]).await?;

    assert!(cart.have_minimum_order_amount().await?);

    Ok(())
}

// The Error Descriptor The Storefront Reads By Key

#[laravel::test]
async fn should_describe_a_below_minimum_cart_with_the_keys_its_consumers_read_by_name(
    _app: Application,
) -> laravel::Result<()> {
    let cart = cart_under_minimum_order_flags(false, false).await?;

    set_config(&[("sales.order_settings.minimum_order.minimum_order_amount", json!(500))]).await?;

    let errors = cart.get_errors().await?;

    assert_eq!(
        errors.keys().map(String::as_str).collect::<Vec<_>>(),
        ["error_code", "message", "amount"]
    );
    assert_eq!(errors["error_code"], json!("MINIMUM_ORDER_AMOUNT"));
    assert_eq!(
        errors["amount"],
        json!(core::load().await?.format_price(Some(500.0), None))
    );

    Ok(())
}

#[laravel::test]
async fn should_prefer_the_configured_description_over_the_generic_minimum_order_message(
    _app: Application,
) -> laravel::Result<()> {
    let cart = cart_under_minimum_order_flags(false, false).await?;

    set_config(&[
        ("sales.order_settings.minimum_order.minimum_order_amount", json!(500)),
        (
            "sales.order_settings.minimum_order.description",
            json!("Spend a little more."),
        ),
    ])
    .await?;

    assert_eq!(cart.get_errors().await?["message"], json!("Spend a little more."));

    Ok(())
}
