//! Port of `packages/Webkul/Shipping/tests/Unit/CarriersTest.php`.
//!
//! The carriers and the `Shipping` facade read the cart from the `Cart` facade, which is handed to
//! them.

use app::checkout::cart::{Cart, CartSession};
use app::models::checkout::{Cart as CartModel, CartAddress, CartItem};
use app::models::core::{Currency, CurrencyExchangeRate};
use app::models::product::Product;
use app::shipping::carriers::{FlatRate, Free};
use app::shipping::{self, CollectedRates};
use app::support::core;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::{create_simple_product, create_virtual_product, decimal};
use crate::support::{assert_price, set_config};

/// `configureCarrier($code, $settings)`: save the carrier's settings, keyed without their
/// `sales.carriers.{code}.` prefix.
async fn configure_carrier(code: &str, settings: &[(&str, Value)]) -> laravel::Result<()> {
    let keys: Vec<String> = settings
        .iter()
        .map(|(key, _)| format!("sales.carriers.{code}.{key}"))
        .collect();
    let settings: Vec<(&str, Value)> = keys
        .iter()
        .zip(settings)
        .map(|(key, (_, value))| (key.as_str(), value.clone()))
        .collect();

    set_config(&settings).await
}

/// `currentCartHolding($lines)`: make a cart holding the products and quantities the current one.
async fn current_cart_holding(lines: Vec<(Product, u32)>) -> laravel::Result<(Cart, CartModel)> {
    let cart = CartModel::factory().create().await?;

    create!(CartAddress::factory() {
        cart_id: cart.id,
        address_type: CartAddress::ADDRESS_TYPE_SHIPPING,
    })
    .await?;

    for (product, quantity) in lines {
        let name = product
            .attribute_value("name")
            .await?
            .as_str()
            .unwrap_or_default()
            .to_owned();

        create!(CartItem::factory().adjust_product() {
            cart_id: cart.id,
            product_id: product.id,
            sku: product.sku.clone(),
            name: name,
            r#type: product.r#type.clone(),
            quantity: quantity,
            additional: json!({ "product_id": product.id, "quantity": quantity }),
        })
        .await?;
    }

    let facade = Cart::new(CartSession::default(), None);

    facade.set_cart(CartModel::query().find_or_fail(cart.id).await?).await?;

    Ok((facade, cart))
}

/// `beforeEach`: both carriers active, the flat rate 10 per unit.
async fn set_up() -> laravel::Result<()> {
    configure_carrier(
        "flatrate",
        &[
            ("active", json!("1")),
            ("title", json!("Flat Rate")),
            ("description", json!("Flat Rate Shipping")),
            ("default_rate", json!("10")),
            ("type", json!("per_unit")),
        ],
    )
    .await?;

    configure_carrier(
        "free",
        &[
            ("active", json!("1")),
            ("title", json!("Free Shipping")),
            ("description", json!("Free Shipping")),
        ],
    )
    .await
}

/// `collect(Shipping::collectRates()['shippingMethods'])->keys()->all()`.
fn carrier_codes(rates: &CollectedRates) -> Vec<&str> {
    rates.shipping_methods.iter().map(|(code, _)| code.as_str()).collect()
}

// Flat Rate

#[laravel::test]
async fn should_charge_the_flat_rate_once_per_unit_of_every_item_that_ships(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    let (cart, _) = current_cart_holding(vec![
        (create_simple_product(json!({})).await?, 3),
        (create_virtual_product(json!({})).await?, 2),
    ])
    .await?;

    let rate = FlatRate.calculate(&cart).await?.expect("the flat rate is offered");

    assert_eq!(rate.carrier, "flatrate");
    assert_eq!(rate.method, "flatrate_flatrate");
    assert_eq!(rate.carrier_title, "Flat Rate");
    assert_price(30.0, rate.base_price.unwrap_or_default(), None);
    assert_price(30.0, rate.price.unwrap_or_default(), None);

    Ok(())
}

#[laravel::test]
async fn should_charge_the_flat_rate_once_per_order_when_it_is_set_up_that_way(
    _app: Application,
) -> laravel::Result<()> {
    set_up().await?;

    configure_carrier("flatrate", &[("type", json!("per_order"))]).await?;

    let (cart, _) = current_cart_holding(vec![(create_simple_product(json!({})).await?, 3)]).await?;

    let rate = FlatRate.calculate(&cart).await?.expect("the flat rate is offered");

    assert_price(10.0, rate.base_price.unwrap_or_default(), None);

    Ok(())
}

#[laravel::test]
async fn should_convert_the_flat_rate_into_the_currency_the_shopper_browses_in(
    _app: Application,
) -> laravel::Result<()> {
    set_up().await?;

    let product = create_simple_product(json!({})).await?;

    let currency = Currency::factory().create().await?;

    create!(CurrencyExchangeRate::factory() {
        target_currency: currency.id,
        rate: decimal(2.0),
    })
    .await?;

    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .expect("there is a current channel");
    db::table("channel_currencies")
        .insert(values! { channel_id: channel_id, currency_id: currency.id })
        .await?;
    core::refresh().await?;

    core::load().await?.set_current_currency(&currency.code);

    let (cart, _) = current_cart_holding(vec![(product, 1)]).await?;

    let rate = FlatRate.calculate(&cart).await?.expect("the flat rate is offered");

    assert_price(10.0, rate.base_price.unwrap_or_default(), None);
    assert_price(20.0, rate.price.unwrap_or_default(), None);

    Ok(())
}

#[laravel::test]
async fn should_offer_no_flat_rate_while_the_carrier_is_switched_off(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    configure_carrier("flatrate", &[("active", json!("0"))]).await?;

    let (cart, _) = current_cart_holding(vec![(create_simple_product(json!({})).await?, 1)]).await?;

    assert!(FlatRate.calculate(&cart).await?.is_none());

    Ok(())
}

// Free Shipping

#[laravel::test]
async fn should_ship_for_nothing_with_the_free_carrier(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    let (cart, _) = current_cart_holding(vec![(create_simple_product(json!({})).await?, 3)]).await?;

    let rate = Free.calculate(&cart).await?.expect("free shipping is offered");

    assert_eq!(rate.carrier, "free");
    assert_eq!(rate.method, "free_free");
    assert_price(0.0, rate.price.unwrap_or_default(), None);
    assert_price(0.0, rate.base_price.unwrap_or_default(), None);

    Ok(())
}

#[laravel::test]
async fn should_offer_no_free_shipping_while_the_carrier_is_switched_off(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    configure_carrier("free", &[("active", json!("0"))]).await?;

    let (cart, _) = current_cart_holding(vec![(create_simple_product(json!({})).await?, 1)]).await?;

    assert!(Free.calculate(&cart).await?.is_none());

    Ok(())
}

// Rate Collection

#[laravel::test]
async fn should_collect_and_store_the_rates_of_every_active_carrier_for_the_cart(
    app: Application,
) -> laravel::Result<()> {
    set_up().await?;

    let (cart, model) = current_cart_holding(vec![(create_simple_product(json!({})).await?, 2)]).await?;

    let rates = shipping::collect_rates(&cart)
        .await?
        .expect("rates are collected for the cart");

    let codes = carrier_codes(&rates);
    assert!(codes.contains(&"flatrate"), "{codes:?}");
    assert!(codes.contains(&"free"), "{codes:?}");

    for method in ["flatrate_flatrate", "free_free"] {
        app.assert_database_has(
            "cart_shipping_rates",
            json!({
                "cart_id": model.id,
                "method": method,
            }),
        )
        .await;
    }

    assert!(shipping::is_method_code_exists(&cart, "flatrate_flatrate").await?);
    assert!(!shipping::is_method_code_exists(&cart, "courier_overnight").await?);

    Ok(())
}

#[laravel::test]
async fn should_leave_a_switched_off_carrier_out_of_the_collected_rates(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    configure_carrier("flatrate", &[("active", json!("0"))]).await?;

    let (cart, _) = current_cart_holding(vec![(create_simple_product(json!({})).await?, 1)]).await?;

    let rates = shipping::collect_rates(&cart)
        .await?
        .expect("rates are collected for the cart");

    assert_eq!(carrier_codes(&rates), ["free"]);

    Ok(())
}

#[laravel::test]
async fn should_collect_nothing_without_a_cart(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    let cart = Cart::new(CartSession::default(), None);

    assert!(shipping::collect_rates(&cart).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn should_list_the_active_shipping_methods_with_their_titles(_app: Application) -> laravel::Result<()> {
    set_up().await?;

    let methods = shipping::get_shipping_methods().await?;

    let flatrate = methods
        .iter()
        .find(|method| method.code == "flatrate")
        .expect("the flat rate is listed");
    assert_eq!(flatrate.method, "flatrate_flatrate");
    assert_eq!(flatrate.method_title, "Flat Rate");

    let free = methods
        .iter()
        .find(|method| method.code == "free")
        .expect("free shipping is listed");
    assert_eq!(free.method, "free_free");

    Ok(())
}
