//! Port of `packages/Webkul/Payment/tests/Concerns/ProvidePaymentHelpers.php`.

use app::checkout::cart::{Cart as CartFacade, CartSession};
use app::models::checkout::{Cart, CartAddress, CartItem, CartPayment, CartShippingRate};
use app::models::customer::Customer;
use app::models::product::Product;
use app::models::sales::Order;
use app::support::{core, php};
use laravel::model::{Relation, create};
use serde_json::{Value, json};

use crate::support::product::{create_simple_product, decimal};
use crate::support::{customer_session, is_empty, json_values};

/// The overrides PHP's `CartFacade::setCart($cart)` still collects the totals of: a cart created
/// inactive or as a buy now cart is no cart `Cart::getCart()` finds, so these are applied once the
/// totals are collected.
const CART_STATE_COLUMNS: [&str; 2] = ["is_active", "is_buy_now"];

/// `createCartWithItems($paymentMethod, $overrides, $productAttributeValues)`: a customer cart
/// holding one simple product, addressed, shipped for free and paid by the given method, with its
/// items (and their products) loaded.
pub async fn create_cart_with_items(
    payment_method: &str,
    overrides: Value,
    product_attribute_values: Value,
) -> laravel::Result<Cart> {
    let product = create_simple_product(product_attribute_values).await?;

    let customer = Customer::factory().create().await?;

    let mut cart = create!(Cart::factory() {
        customer_id: customer.id,
        customer_first_name: customer.first_name.clone(),
        customer_last_name: customer.last_name.clone(),
        customer_email: customer.email.clone(),
        is_guest: false,
        shipping_method: "free_free",
    })
    .await?;

    let (state, overrides) = split_cart_state(overrides);

    if !is_empty(&overrides) {
        cart.update_values(json_values(&overrides)).await?;
    }

    let quantity = 1u32;
    let price = number(&product.attribute_value("price").await?);
    let converted_price = core::load().await?.convert_price(price, None).await?;
    let weight = number(&product.attribute_value("weight").await?);
    let name = product.attribute_value("name").await?.as_str().map(str::to_owned);
    let total = converted_price * f64::from(quantity);

    create!(CartItem::factory() {
        cart_id: cart.id,
        product_id: product.id,
        sku: product.sku.clone(),
        quantity: quantity,
        name: name,
        price: decimal(converted_price),
        price_incl_tax: decimal(converted_price),
        base_price: decimal(price),
        base_price_incl_tax: decimal(price),
        total: decimal(total),
        total_incl_tax: decimal(total),
        base_total: decimal(price * f64::from(quantity)),
        weight: decimal(weight),
        total_weight: decimal(weight * f64::from(quantity)),
        base_total_weight: decimal(weight * f64::from(quantity)),
        r#type: product.r#type.clone(),
        additional: json!({
            "product_id": product.id,
            "rating": "0",
            "is_buy_now": "0",
            "quantity": "1",
        }),
    })
    .await?;

    create!(CartAddress::factory() {
        cart_id: cart.id,
        customer_id: customer.id,
        address_type: CartAddress::ADDRESS_TYPE_BILLING,
    })
    .await?;

    let cart_shipping_address = create!(CartAddress::factory() {
        cart_id: cart.id,
        customer_id: customer.id,
        address_type: CartAddress::ADDRESS_TYPE_SHIPPING,
    })
    .await?;

    create!(CartPayment::factory() {
        cart_id: cart.id,
        method: payment_method,
        method_title: php::ucfirst(payment_method),
    })
    .await?;

    create!(CartShippingRate::factory() {
        carrier: "free",
        carrier_title: "Free shipping",
        method: "free_free",
        method_title: "Free Shipping",
        method_description: "Free Shipping",
        cart_address_id: cart_shipping_address.id,
        cart_id: cart.id,
    })
    .await?;

    cart.refresh().await?;

    // `CartFacade::setCart($cart); CartFacade::collectTotals();`
    let facade = CartFacade::new(CartSession::default(), None);
    facade.set_cart(cart.clone()).await?;
    facade.collect_totals().await?;

    if !is_empty(&state) {
        cart.update_values(json_values(&state)).await?;
    }

    fresh_cart(&cart).await
}

/// `$cart->fresh()`, with its items and their products loaded.
pub async fn fresh_cart(cart: &Cart) -> laravel::Result<Cart> {
    let mut cart = Cart::find_or_fail(cart.id).await?;
    cart.load(Cart::items.with(CartItem::product)).await?;
    Ok(cart)
}

/// `$cart->items->first()->product->name`.
pub async fn product_name(product: &Product) -> laravel::Result<String> {
    Ok(product
        .attribute_value("name")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

fn split_cart_state(overrides: Value) -> (Value, Value) {
    let mut state = serde_json::Map::new();
    let mut rest = serde_json::Map::new();

    if let Value::Object(overrides) = overrides {
        for (column, value) in overrides {
            if CART_STATE_COLUMNS.contains(&column.as_str()) {
                state.insert(column, value);
            } else {
                rest.insert(column, value);
            }
        }
    }

    (Value::Object(state), Value::Object(rest))
}

fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => text.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// `Order::query()->where('cart_id', $cart->id)->first()`.
pub async fn order_for_cart(cart: &Cart) -> laravel::Result<Option<Order>> {
    Order::query().filter(Order::cart_id.eq(cart.id as i32)).first().await
}

/// `Order::query()->where('cart_id', $cart->id)->exists()`.
pub async fn cart_has_order(cart: &Cart) -> laravel::Result<bool> {
    Order::query().filter(Order::cart_id.eq(cart.id as i32)).exists().await
}

/// The session a request carries for PHP's `CartFacade::setCart($cart)` to still hold on to: the
/// cart's customer signed in, or a guest whose session names the guest cart. Bagisto's facade
/// keeps the cart it was given across the test's requests; the Rust app finds it from the
/// request, as `Cart::initCart` does.
pub fn cart_session(cart: &Cart) -> Value {
    match cart.customer_id {
        Some(customer_id) => customer_session(customer_id),
        None => json!({ "cart": { "id": cart.id } }),
    }
}

/// The overrides that make `createCartWithItems` a guest's cart, for the tests whose request PHP
/// sends as a guest while the facade holds the cart: only a cart without a customer is one a
/// guest's session can name (`Cart::sessionCart`).
pub fn guest_cart() -> Value {
    json!({ "customer_id": null, "is_guest": true })
}
