//! Port of `packages/Webkul/Checkout/tests/Feature/CartItemTaxTest.php`.

use std::collections::HashMap;

use app::checkout::cart::{Cart, CartSession};
use app::models::checkout::{Cart as CartModel, CartItem};
use app::models::product::Product;
use app::models::tax::{TaxCategory, TaxMap, TaxRate};
use app::support::core;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::{create_simple_product, decimal};
use crate::support::{assert_price, set_config};

/// `taxCategoryChargingAtShippingOrigin($rate)`: tax everything at the rate from the shipping
/// origin, so the rate needs no cart address.
async fn tax_category_charging_at_shipping_origin(rate: f64) -> laravel::Result<TaxCategory> {
    set_config(&[
        ("sales.taxes.calculation.based_on", json!("shipping_origin")),
        ("sales.shipping.origin.country", json!("US")),
        ("sales.shipping.origin.state", json!("")),
        ("sales.shipping.origin.zipcode", json!("12345")),
    ])
    .await?;

    let tax_rate = create!(TaxRate::factory() {
        country: "US",
        state: "",
        zip_code: "*",
        tax_rate: decimal(rate),
    })
    .await?;

    let tax_category = TaxCategory::factory().create().await?;

    create!(TaxMap::factory() {
        tax_category_id: tax_category.id,
        tax_rate_id: tax_rate.id,
    })
    .await?;

    Ok(tax_category)
}

/// `productTaxedUnder($taxCategory)`: a 100.00 product taxed under the category.
async fn product_taxed_under(tax_category: &TaxCategory) -> laravel::Result<Product> {
    let channel = core::load()
        .await?
        .current_channel_code()
        .unwrap_or_default()
        .to_owned();

    create_simple_product(json!({
        "price": { "float_value": 100 },
        "tax_category_id": { "integer_value": tax_category.id, "channel": channel },
    }))
    .await
}

/// `Cart::getCart()`.
async fn held_cart(cart: &Cart) -> laravel::Result<CartModel> {
    Ok(cart.get_cart().await?.expect("the facade holds a cart"))
}

/// A decimal column as PHP's `(float)` reads it.
fn float(value: Option<Decimal>) -> f64 {
    value.and_then(|value| value.to_f64()).unwrap_or_default()
}

/// `TaxCategory::delete()`.
async fn delete_tax_category(tax_category: &TaxCategory) -> laravel::Result<()> {
    TaxCategory::query()
        .filter(TaxCategory::id.eq(tax_category.id))
        .delete()
        .await?;

    Ok(())
}

/// `CartItem::query()->where('cart_id', $cartId)->firstOrFail()`.
async fn first_item_of(cart_id: u32) -> laravel::Result<CartItem> {
    CartItem::query()
        .filter(CartItem::cart_id.eq(cart_id))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("the cart holds no item"))
}

// Tax On Items Written One After Another In The Same Request

#[laravel::test]
async fn should_tax_a_product_it_has_just_written_beside_the_one_the_cart_already_held(
    _app: Application,
) -> laravel::Result<()> {
    let tax_category = tax_category_charging_at_shipping_origin(10.0).await?;

    let first = product_taxed_under(&tax_category).await?;

    let second = product_taxed_under(&tax_category).await?;

    let cart = Cart::new(CartSession::default(), None);

    cart.add_product(&first, json!({ "product_id": first.id, "quantity": 1 }))
        .await?;

    cart.add_product(&second, json!({ "product_id": second.id, "quantity": 1 }))
        .await?;

    let held = held_cart(&cart).await?;

    let tax_amounts: HashMap<u32, f64> = CartItem::query()
        .filter(CartItem::cart_id.eq(held.id))
        .get()
        .await?
        .into_iter()
        .map(|item| (item.product_id, float(item.tax_amount)))
        .collect();

    assert_price(10.0, tax_amounts[&first.id], None);
    assert_price(10.0, tax_amounts[&second.id], None);
    assert_price(20.0, float(held.tax_total), None);

    Ok(())
}

// Tax Left Behind By A Category That Has Gone

#[laravel::test]
async fn should_take_the_tax_off_an_item_once_the_category_it_was_taxed_under_has_been_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let tax_category = tax_category_charging_at_shipping_origin(10.0).await?;

    let product = product_taxed_under(&tax_category).await?;

    let cart = Cart::new(CartSession::default(), None);

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    assert_eq!(float(held_cart(&cart).await?.tax_total), 10.0);

    delete_tax_category(&tax_category).await?;

    cart.collect_totals().await?;

    let item = first_item_of(held_cart(&cart).await?.id).await?;

    assert_price(0.0, float(item.tax_amount), None);
    assert_eq!(item.applied_tax_rate, None);
    assert_price(
        item.total.to_f64().unwrap_or_default(),
        item.total_incl_tax.to_f64().unwrap_or_default(),
        None,
    );
    assert_price(0.0, float(held_cart(&cart).await?.tax_total), None);

    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_store_tax_category_when_the_item_category_it_was_taxed_under_is_gone(
    _app: Application,
) -> laravel::Result<()> {
    let gone = tax_category_charging_at_shipping_origin(10.0).await?;

    let product = product_taxed_under(&gone).await?;

    let fallback = tax_category_charging_at_shipping_origin(5.0).await?;

    set_config(&[("sales.taxes.categories.product", json!(fallback.id))]).await?;

    let cart = Cart::new(CartSession::default(), None);

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    assert_price(10.0, float(held_cart(&cart).await?.tax_total), None);

    delete_tax_category(&gone).await?;

    cart.collect_totals().await?;

    let item = first_item_of(held_cart(&cart).await?.id).await?;

    assert_price(5.0, float(item.tax_amount), None);
    assert_price(5.0, float(held_cart(&cart).await?.tax_total), None);

    Ok(())
}
