//! Port of `packages/Webkul/Shop/tests/Feature/Checkout`.

use app::models::checkout::{Cart, CartItem, CartShippingRate};
use app::models::customer::Customer;
use app::models::product::{Product, ProductDownloadableLink};
use app::models::sales::{Order, OrderItem};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::shop::{Shopper, data_get};
use crate::support::{merge, route};

mod cart;
mod cart_address_request;
mod cart_page;
mod cart_quantity;
mod cart_rule_shipping_discount;
mod cart_rule_validity;
mod cart_shipping_tax;
#[allow(clippy::module_inception)]
mod checkout;
mod checkout_message;
mod composite_cart_atomicity;
mod coupon_usage_limit;
mod customizable_option_file;
mod downloadable_link_scope;
mod json_method_spoofing;
mod negative_quantity;
mod reserved_purchase;
mod selected_option_ownership;
mod stale_shipping_rate;
mod wishlist_move_atomicity;

/// `Cart::getCart()` for the shopper: their active cart, which the test expects to exist.
pub async fn current_cart(shopper: &Shopper) -> laravel::Result<Cart> {
    shopper
        .cart_facade()
        .await?
        .get_cart()
        .await?
        .ok_or_else(|| laravel::Error::msg("The shopper has no cart."))
}

/// `Cart::getCart()->selected_shipping_rate` for the shopper, which the test expects to exist.
pub async fn selected_shipping_rate(shopper: &Shopper) -> laravel::Result<CartShippingRate> {
    current_cart(shopper)
        .await?
        .selected_shipping_rate()
        .await?
        .ok_or_else(|| laravel::Error::msg("The cart has no selected shipping rate."))
}

/// `$response->json($path)` as an id.
pub fn id_at(response: &TestResponse, path: &str) -> u32 {
    data_get(&response.json(), path).as_u64().unwrap_or_default() as u32
}

/// `Customer::factory()->create(['password' => Hash::make($password)])`.
pub async fn customer_with_password(password: &str) -> laravel::Result<Customer> {
    create!(Customer::factory() {
        password: Some(laravel::hash::make(password).await?.into_string()),
    })
    .await
}

/// `post(route('shop.customer.session.create'), [...])`: the shopper signs in through the login
/// form, in their session.
pub async fn sign_in_through_the_form(shopper: &Shopper, email: Option<&str>, password: &str) -> TestResponse {
    shopper
        .send(
            shopper
                .post(route("shop.customer.session.create"))
                .form(json!({ "email": email, "password": password })),
        )
        .await
}

/// The address, shipping and payment steps of a checkout, each asserted OK, for the buy now cart
/// the token names, or the shopper's cart when `None`.
pub async fn complete_checkout_steps(shopper: &Shopper, buy_now: Option<&str>) {
    let with_token = |data: Value| match buy_now {
        Some(token) => merge(json!({ "buy_now": token }), data),
        None => data,
    };

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            with_token(json!({
                "billing": merge(shopper.storefront_address(json!({})), json!({ "use_for_shipping": true })),
                "shipping": shopper.storefront_address(json!({})),
            })),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            with_token(json!({ "shipping_method": "free_free" })),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            with_token(json!({ "payment": { "method": "cashondelivery" } })),
        )
        .await
        .assert_ok();
}

/// The value of a query string parameter of a URL, percent-decoded, as `parse_str` reads it.
pub fn query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split_once('?')?.1;

    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));

        (percent_decode(name) == key).then(|| percent_decode(value))
    })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'+' => decoded.push(b' '),
            b'%' if i + 2 < bytes.len() => match u8::from_str_radix(&text[i + 1..i + 3], 16) {
                Ok(byte) => {
                    decoded.push(byte);
                    i += 2;
                }
                Err(_) => decoded.push(b'%'),
            },
            byte => decoded.push(byte),
        }
        i += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

/// `Storage::fake()`: the default disk replaced with an empty fake for the test.
pub fn fake_default_disk(app: &Application) -> laravel::Result<FakeDisk> {
    storage::fake(&app.config().filesystems.default)
}

/// `Storage::allFiles($directory)`.
pub async fn all_files(disk: &FakeDisk, directory: &str) -> laravel::Result<Vec<String>> {
    disk.all_files(directory).try_collect().await
}

/// `$order->items->first()`.
pub async fn first_order_item(order: &Order) -> laravel::Result<OrderItem> {
    OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .order_by(OrderItem::id)
        .first_or_fail()
        .await
}

/// `$cart->items`: the cart's top-level items, in the order they were added.
pub async fn cart_items(cart: &Cart) -> laravel::Result<Vec<CartItem>> {
    CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id))
        .filter(CartItem::parent_id.is_null())
        .order_by(CartItem::id)
        .get()
        .await
}

/// `(float) $decimal`.
pub fn dec(value: &Decimal) -> f64 {
    value.to_f64().unwrap_or_default()
}

/// `CartItem::latest('id')->first()`.
pub async fn latest_cart_item() -> laravel::Result<CartItem> {
    CartItem::query()
        .order_by(CartItem::id.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("There is no cart item."))
}

/// `$product->downloadable_links->pluck('id')->all()`.
pub async fn downloadable_link_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    ProductDownloadableLink::query()
        .filter(ProductDownloadableLink::product_id.eq(product.id))
        .order_by(ProductDownloadableLink::id)
        .pluck(ProductDownloadableLink::id)
        .await
}

/// `assertOnlyJsonValidationErrors($fields)`: the response's JSON `errors` name exactly these
/// fields.
pub fn assert_only_json_validation_errors(response: &TestResponse, fields: &[&str]) {
    let body = response.json();

    let mut actual: Vec<String> = body["errors"]
        .as_object()
        .map(|errors| errors.keys().cloned().collect())
        .unwrap_or_default();
    actual.sort();

    let mut expected: Vec<String> = fields.iter().map(|field| (*field).to_owned()).collect();
    expected.sort();

    assert_eq!(
        actual, expected,
        "the response should have validation errors for only these fields"
    );
}

/// `(bool) $value`, as PHP casts an attribute value.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(values) => !values.is_empty(),
        Value::Object(_) => true,
    }
}

/// `(float) $value`: a JSON number, or a numeric string, as a float.
pub fn float(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => 0.0,
    }
}
