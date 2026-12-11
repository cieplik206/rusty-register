//! Port of `packages/Webkul/Checkout/tests/Feature/CartAddressTest.php`.
//!
//! `$cart->billing_address` / `$cart->shipping_address` are the cart's `hasOne` addresses of
//! each type, read here with the query those relations run.

use app::checkout::cart::{BillingAddressNotFound, Cart, CartSession};
use app::models::checkout::{Cart as CartModel, CartAddress, CartItem};
use app::models::customer::{Customer, CustomerAddress};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::merge;
use crate::support::product::{create_simple_product, create_virtual_product, decimal};

/// `cartAwaitingAddresses($productType)`: a guest cart holding one unit of a product of the type,
/// with no addresses yet, held by the facade; and the cart as it was then written.
async fn cart_awaiting_addresses(product_type: &str) -> laravel::Result<(Cart, CartModel)> {
    let product = if product_type == "virtual" {
        create_virtual_product(json!({ "price": { "float_value": 100 } })).await?
    } else {
        create_simple_product(json!({ "price": { "float_value": 100 } })).await?
    };

    let cart = create!(CartModel::factory() {
        customer_id: None::<u32>,
        is_guest: true,
    })
    .await?;

    let name = product
        .attribute_value("name")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned();

    create!(CartItem::factory() {
        cart_id: cart.id,
        product_id: product.id,
        sku: product.sku.clone(),
        quantity: 1u32,
        name: name,
        price: decimal(100.0),
        base_price: decimal(100.0),
        total: decimal(100.0),
        base_total: decimal(100.0),
        r#type: product.r#type.clone(),
        additional: json!({ "product_id": product.id, "quantity": 1 }),
    })
    .await?;

    let facade = Cart::new(CartSession::default(), None);

    facade.set_cart(cart.clone()).await?;

    Ok((facade, CartModel::query().find_or_fail(cart.id).await?))
}

/// `addressParams($overrides)`: request-shaped address params, whose `address` arrives as lines
/// rather than a joined string.
fn address_params(overrides: Value) -> Value {
    merge(
        json!({
            "first_name": "Asha",
            "last_name": "Rao",
            "email": "asha@example.test",
            "address": ["12 Linking Road", "Bandra"],
            "country": "IN",
            "state": "MH",
            "city": "Mumbai",
            "postcode": "400050",
            "phone": "+919900000000",
            "use_for_shipping": false,
        }),
        overrides,
    )
}

/// `$cart->billing_address` or `$cart->shipping_address`: the cart's address of the type.
async fn address_of(cart: &CartModel, address_type: &str) -> laravel::Result<Option<CartAddress>> {
    CartAddress::query()
        .filter(CartAddress::cart_id.eq(cart.id))
        .filter(CartAddress::address_type.eq(address_type))
        .first()
        .await
}

/// `Cart::getCart()`.
async fn held_cart(cart: &Cart) -> laravel::Result<CartModel> {
    Ok(cart.get_cart().await?.expect("the facade holds a cart"))
}

/// `Cart::getCart()->billing_address`, which the test then reads.
async fn billing_address(cart: &Cart) -> laravel::Result<CartAddress> {
    Ok(address_of(&held_cart(cart).await?, CartAddress::ADDRESS_TYPE_BILLING)
        .await?
        .expect("the cart has a billing address"))
}

/// `Cart::getCart()->shipping_address`, which the test then reads.
async fn shipping_address(cart: &Cart) -> laravel::Result<CartAddress> {
    Ok(address_of(&held_cart(cart).await?, CartAddress::ADDRESS_TYPE_SHIPPING)
        .await?
        .expect("the cart has a shipping address"))
}

/// `$cart->customer_id = $customer->id; $cart->is_guest = false; $cart->save();
/// Cart::setCart($cart->fresh());`.
async fn hand_cart_to(facade: &Cart, cart: &CartModel, customer: &Customer) -> laravel::Result<()> {
    update!(CartModel::query().filter(CartModel::id.eq(cart.id)) {
        customer_id: customer.id,
        is_guest: false,
    })
    .await?;

    facade.set_cart(CartModel::query().find_or_fail(cart.id).await?).await
}

// Saving Addresses Writes Both Sides And The Cart's Own Details

#[laravel::test]
async fn should_copy_the_billing_address_to_shipping_when_asked_to_use_it_for_shipping(
    _app: Application,
) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({ "billing": address_params(json!({ "use_for_shipping": true })) }))
        .await?;

    let held = held_cart(&cart).await?;
    let billing = address_of(&held, CartAddress::ADDRESS_TYPE_BILLING)
        .await?
        .expect("the cart has a billing address");
    let shipping = address_of(&held, CartAddress::ADDRESS_TYPE_SHIPPING)
        .await?
        .expect("the cart has a shipping address");

    assert_eq!(shipping.first_name, "Asha");
    assert_eq!(shipping.country.as_deref(), Some("IN"));
    assert_eq!(shipping.address, billing.address);

    Ok(())
}

#[laravel::test]
async fn should_keep_a_posted_shipping_address_separate_from_the_billing_one(_app: Application) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({
        "billing": address_params(json!({})),
        "shipping": address_params(json!({
            "first_name": "Devi",
            "address": ["99 Market Street"],
            "country": "US",
            "state": "CA",
            "city": "San Francisco",
            "postcode": "94103",
        })),
    }))
    .await?;

    let billing = billing_address(&cart).await?;
    let shipping = shipping_address(&cart).await?;

    assert_eq!(billing.country.as_deref(), Some("IN"));
    assert_eq!(shipping.country.as_deref(), Some("US"));
    assert_eq!(shipping.first_name, "Devi");

    Ok(())
}

#[laravel::test]
async fn should_take_the_cart_customer_details_off_the_billing_address_it_just_saved(
    _app: Application,
) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({ "billing": address_params(json!({ "use_for_shipping": true })) }))
        .await?;

    let held = held_cart(&cart).await?;

    assert_eq!(held.customer_email.as_deref(), Some("asha@example.test"));
    assert_eq!(held.customer_first_name.as_deref(), Some("Asha"));
    assert_eq!(held.customer_last_name.as_deref(), Some("Rao"));

    Ok(())
}

#[laravel::test]
async fn should_join_the_posted_address_lines_into_one_stored_string(_app: Application) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({ "billing": address_params(json!({})) }))
        .await?;

    assert_eq!(billing_address(&cart).await?.address, "12 Linking Road\nBandra");

    Ok(())
}

// The Saved Customer Address A Cart Address Was Taken From

#[laravel::test]
async fn should_link_a_cart_address_to_the_saved_customer_address_it_came_from(
    _app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let saved_address = create!(CustomerAddress::factory() {
        customer_id: customer.id,
        address_type: CustomerAddress::ADDRESS_TYPE,
    })
    .await?;

    let (cart, model) = cart_awaiting_addresses("simple").await?;

    hand_cart_to(&cart, &model, &customer).await?;

    cart.save_addresses(json!({
        "billing": address_params(json!({
            "id": saved_address.id,
            "address_type": "customer",
            "use_for_shipping": true,
        })),
    }))
    .await?;

    assert_eq!(billing_address(&cart).await?.parent_address_id, Some(saved_address.id));

    Ok(())
}

#[laravel::test]
async fn should_not_link_a_cart_address_to_a_saved_address_belonging_to_someone_else(
    _app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let someone_else = create!(CustomerAddress::factory() {
        customer_id: Customer::factory().create().await?.id,
        address_type: CustomerAddress::ADDRESS_TYPE,
    })
    .await?;

    let (cart, model) = cart_awaiting_addresses("simple").await?;

    hand_cart_to(&cart, &model, &customer).await?;

    cart.save_addresses(json!({
        "billing": address_params(json!({
            "id": someone_else.id,
            "address_type": "customer",
            "use_for_shipping": true,
        })),
    }))
    .await?;

    assert_eq!(billing_address(&cart).await?.parent_address_id, None);

    Ok(())
}

// What A Shipping Address Is Not Written For

#[laravel::test]
async fn should_write_no_shipping_address_for_a_cart_holding_nothing_stockable(
    _app: Application,
) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("virtual").await?;

    cart.save_addresses(json!({ "billing": address_params(json!({ "use_for_shipping": true })) }))
        .await?;

    assert!(
        address_of(&held_cart(&cart).await?, CartAddress::ADDRESS_TYPE_SHIPPING)
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn should_refuse_to_write_a_shipping_address_before_a_billing_address_exists(
    _app: Application,
) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    let error = cart
        .update_or_create_shipping_address(address_params(json!({})))
        .await
        .expect_err("a shipping address was written before the billing address");

    assert!(error.downcast_ref::<BillingAddressNotFound>().is_some(), "{error:#}");

    Ok(())
}

#[laravel::test]
async fn should_never_create_a_shipping_address_that_is_the_customer_default(_app: Application) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({
        "billing": address_params(json!({ "default_address": 1 })),
        "shipping": address_params(json!({ "default_address": 1, "country": "US", "state": "CA" })),
    }))
    .await?;

    assert_eq!(i32::from(shipping_address(&cart).await?.default_address), 0);

    Ok(())
}

// Only The Whitelisted Fields Reach The Database

#[laravel::test]
async fn should_ignore_a_posted_field_that_is_not_one_an_address_is_built_from(
    _app: Application,
) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({
        "billing": address_params(json!({ "cart_id": 99999, "address_type": "nonsense" })),
    }))
    .await?;

    let held = held_cart(&cart).await?;
    let billing = address_of(&held, CartAddress::ADDRESS_TYPE_BILLING)
        .await?
        .expect("the cart has a billing address");

    assert_eq!(billing.cart_id, Some(held.id));
    assert_eq!(billing.address_type, CartAddress::ADDRESS_TYPE_BILLING);

    Ok(())
}

#[laravel::test]
async fn should_keep_a_vat_id_on_billing_and_leave_it_off_shipping_which_is_not_built_from_one(
    _app: Application,
) -> laravel::Result<()> {
    let (cart, _) = cart_awaiting_addresses("simple").await?;

    cart.save_addresses(json!({
        "billing": address_params(json!({ "vat_id": "GB123456789" })),
        "shipping": address_params(json!({ "vat_id": "GB999999999", "country": "US", "state": "CA" })),
    }))
    .await?;

    assert_eq!(billing_address(&cart).await?.vat_id.as_deref(), Some("GB123456789"));
    assert_eq!(shipping_address(&cart).await?.vat_id, None);

    Ok(())
}
