//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CartShippingTaxTest.php`.

use app::models::checkout::{Cart, CartItem, CartShippingRate};
use app::models::tax::{TaxCategory, TaxMap, TaxRate};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{current_cart, dec, selected_shipping_rate};
use crate::support::product::{create_simple_product, decimal};
use crate::support::shop::Shopper;
use crate::support::{route, set_config};

/// `taxShippingAndProductsToUs($rate)`: everything shipped to the US taxed at the rate, for
/// shipping and for products alike.
async fn tax_shipping_and_products_to_us(rate: f64) -> laravel::Result<()> {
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

    set_config(&[
        ("sales.taxes.calculation.based_on", json!("shipping_address")),
        ("sales.taxes.categories.shipping", json!(tax_category.id)),
    ])
    .await
}

/// `cartWithTaxedFlatRateShipping($shippingPrices)`: a cart of one product shipped to a US
/// address by flat rate, under the shipping tax setting, and its selected shipping rate.
async fn cart_with_taxed_flat_rate_shipping(
    shopper: &Shopper,
    shipping_prices: &str,
) -> laravel::Result<CartShippingRate> {
    set_config(&[("sales.taxes.calculation.shipping_prices", json!(shipping_prices))]).await?;

    tax_shipping_and_products_to_us(10.0).await?;

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    shopper.login_as_customer(None).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": shopper.storefront_address(json!({ "use_for_shipping": true })) }),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "flatrate_flatrate" }),
        )
        .await
        .assert_ok();

    shopper.cart_facade().await?.collect_totals().await?;

    selected_shipping_rate(shopper).await
}

/// `Cart::getCart()->items->first()`.
async fn first_item(cart: &Cart) -> laravel::Result<CartItem> {
    CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id))
        .filter(CartItem::parent_id.is_null())
        .order_by(CartItem::id)
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("The cart has no items."))
}

// Shipping Tax Is Broken Out Of Or Added To The Rate

#[laravel::test]
async fn should_add_the_tax_on_top_of_an_excluding_tax_shipping_rate(app: Application) -> laravel::Result<()> {
    let rate = cart_with_taxed_flat_rate_shipping(&Shopper::new(&app), "excluding_tax").await?;

    assert_eq!(rate.price.unwrap_or_default(), 10.0);
    assert_eq!(dec(&rate.tax_amount), 1.0);
    assert_eq!(dec(&rate.price_incl_tax), 11.0);
    Ok(())
}

#[laravel::test]
async fn should_break_the_tax_out_of_an_including_tax_shipping_rate(app: Application) -> laravel::Result<()> {
    let rate = cart_with_taxed_flat_rate_shipping(&Shopper::new(&app), "including_tax").await?;

    assert_eq!(dec(&rate.price_incl_tax), 10.0);
    assert_eq!(round2(dec(&rate.tax_amount)), 0.91);
    assert_eq!(round2(rate.price.unwrap_or_default()), 9.09);
    Ok(())
}

/// `round($value, 2)`.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

// The Chosen Shipping Rate Reaches The Cart's Totals

#[laravel::test]
async fn should_carry_the_chosen_shipping_rate_into_the_cart_totals(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    cart_with_taxed_flat_rate_shipping(&shopper, "excluding_tax").await?;

    let cart = current_cart(&shopper).await?;

    assert_eq!(cart.sub_total.as_ref().map(dec).unwrap_or_default(), 100.0);
    assert_eq!(dec(&cart.shipping_amount), 10.0);
    assert_eq!(dec(&cart.shipping_amount_incl_tax), 11.0);
    assert_eq!(cart.tax_total.as_ref().map(dec).unwrap_or_default(), 1.0);
    assert_eq!(cart.grand_total.as_ref().map(dec).unwrap_or_default(), 111.0);
    Ok(())
}

// A Custom Price Is What The Item Is Repriced To

#[laravel::test]
async fn should_reprice_an_item_to_its_custom_price_when_the_totals_are_collected(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    shopper.login_as_customer(None).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let item = first_item(&current_cart(&shopper).await?).await?;

    assert_eq!(dec(&item.price), 100.0);

    update!(CartItem::query().filter(CartItem::id.eq(item.id)) {
        custom_price: Some(decimal(42.0)),
    })
    .await?;

    shopper.cart_facade().await?.collect_totals().await?;

    assert_eq!(dec(&first_item(&current_cart(&shopper).await?).await?.price), 42.0);
    Ok(())
}

// Shipping Tax Left Behind When Its Rate Stops Applying

#[laravel::test]
async fn should_take_the_stale_tax_off_the_shipping_rate_when_no_rate_applies_but_the_category_stays(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    cart_with_taxed_flat_rate_shipping(&shopper, "excluding_tax").await?;

    assert_eq!(dec(&selected_shipping_rate(&shopper).await?.tax_amount), 1.0);

    TaxMap::query().delete().await?;

    shopper.cart_facade().await?.collect_totals().await?;

    let rate = selected_shipping_rate(&shopper).await?;

    assert_eq!(dec(&rate.tax_amount), 0.0);
    assert_eq!(dec(&rate.price_incl_tax), rate.price.unwrap_or_default());
    assert_eq!(
        current_cart(&shopper)
            .await?
            .tax_total
            .as_ref()
            .map(dec)
            .unwrap_or_default(),
        0.0
    );
    Ok(())
}
