//! Port of `packages/Webkul/Checkout/tests/Feature/CartTaxAddressTest.php`.
//!
//! `$cart->selected_shipping_rate` is the cart's shipping rate of its `shipping_method`, read here
//! with the query that accessor runs. `Event::listen($name, ...)` registered part way through a
//! test becomes a listener the test's application registers up front, recording only once the test
//! asked for it.

use std::sync::{Arc, Mutex, PoisonError};

use app::checkout::cart::{Cart, CartSession};
use app::checkout::events::{
    CartItemsTaxCalculated, CartItemsTaxCalculating, CartShippingTaxCalculated, CartShippingTaxCalculating,
};
use app::models::checkout::{Cart as CartModel, CartAddress, CartItem, CartShippingRate};
use app::models::customer::Customer;
use app::models::tax::{TaxCategory, TaxMap, TaxRate};
use app::support::core;
use laravel::container::Inject;
use laravel::event::Event;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::{create_simple_product, create_virtual_product, decimal};
use crate::support::{assert_price, set_config};

/// The `$fired` array of the event tests: the names recorded since [`Fired::record`] asked for
/// them, in order.
#[derive(Clone, Default)]
struct Fired(Arc<Mutex<(Vec<&'static str>, Vec<&'static str>)>>);

impl Fired {
    fn record(&self, names: &[&'static str]) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .extend_from_slice(names);
    }

    fn fire(&self, name: &'static str) {
        let mut recording = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if recording.0.contains(&name) {
            recording.1.push(name);
        }
    }

    fn fired(&self) -> Vec<&'static str> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1.clone()
    }
}

/// An application whose listeners record the tax events into [`Fired`].
fn app_recording_tax_events() -> Application {
    app::testing::configure()
        .with_services(|app| {
            app.instance(Fired::default());
        })
        .with_events(|events, _| {
            events
                .listen_at_dispatch(async |_: Event<CartItemsTaxCalculating>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.calculate.items.tax.before");
                })
                .listen_at_dispatch(async |_: Event<CartItemsTaxCalculated>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.calculate.items.tax.after");
                })
                .listen_at_dispatch(async |_: Event<CartShippingTaxCalculating>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.calculate.shipping.tax.before");
                })
                .listen_at_dispatch(async |_: Event<CartShippingTaxCalculated>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.calculate.shipping.tax.after");
                });
        })
        .create()
}

/// `Event::listen($name, ...)` for each of the names.
async fn record(app: &Application, names: &[&'static str]) -> Fired {
    let fired = (*app.resolve::<Fired>().await).clone();

    fired.record(names);

    fired
}

/// `taxCategoryCharging($ratesByCountry)`: one tax category charging a different rate in each
/// country, so the rate a total is taxed at says which address the tax was calculated against.
async fn tax_category_charging(rates_by_country: &[(&str, f64)]) -> laravel::Result<TaxCategory> {
    let tax_category = TaxCategory::factory().create().await?;

    for (country, rate) in rates_by_country {
        let tax_rate = create!(TaxRate::factory() {
            country: *country,
            state: "",
            zip_code: "*",
            tax_rate: decimal(*rate),
        })
        .await?;

        create!(TaxMap::factory() {
            tax_category_id: tax_category.id,
            tax_rate_id: tax_rate.id,
        })
        .await?;
    }

    Ok(tax_category)
}

/// `cartBilledToIndiaShippedToUs($productType, $taxCategory)`: a cart of one 100.00 product
/// billed to India and shipped to the United States, held by the facade.
async fn cart_billed_to_india_shipped_to_us(product_type: &str, tax_category: &TaxCategory) -> laravel::Result<Cart> {
    let channel = core::load()
        .await?
        .current_channel_code()
        .unwrap_or_default()
        .to_owned();
    let overrides = json!({
        "price": { "float_value": 100 },
        "tax_category_id": { "integer_value": tax_category.id, "channel": channel },
    });

    let product = if product_type == "virtual" {
        create_virtual_product(overrides).await?
    } else {
        create_simple_product(overrides).await?
    };

    let customer = Customer::factory().create().await?;

    let cart = create!(CartModel::factory() {
        customer_id: customer.id,
        customer_email: customer.email.clone(),
        is_guest: false,
        shipping_method: "flatrate_flatrate",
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
        price_incl_tax: decimal(100.0),
        base_price: decimal(100.0),
        base_price_incl_tax: decimal(100.0),
        total: decimal(100.0),
        total_incl_tax: decimal(100.0),
        base_total: decimal(100.0),
        base_total_incl_tax: decimal(100.0),
        r#type: product.r#type.clone(),
        additional: json!({ "product_id": product.id, "quantity": 1 }),
    })
    .await?;

    create!(CartAddress::factory() {
        cart_id: cart.id,
        customer_id: customer.id,
        address_type: CartAddress::ADDRESS_TYPE_BILLING,
        country: "IN",
        state: "DL",
        postcode: "110001",
    })
    .await?;

    let shipping_address = create!(CartAddress::factory() {
        cart_id: cart.id,
        customer_id: customer.id,
        address_type: CartAddress::ADDRESS_TYPE_SHIPPING,
        country: "US",
        state: "CA",
        postcode: "90001",
    })
    .await?;

    create!(CartShippingRate::factory() {
        cart_id: cart.id,
        cart_address_id: shipping_address.id,
        carrier: "flatrate",
        carrier_title: "Flat Rate",
        method: "flatrate_flatrate",
        method_title: "Flat Rate",
        method_description: "Flat Rate",
        price: 50.0,
        base_price: 50.0,
        price_incl_tax: decimal(50.0),
        base_price_incl_tax: decimal(50.0),
    })
    .await?;

    let facade = Cart::new(CartSession::default(), None);

    facade.set_cart(cart).await?;

    Ok(facade)
}

/// `itemTaxAfterCollecting()`: the tax the cart's single item was charged once the totals were
/// collected.
async fn item_tax_after_collecting(cart: &Cart) -> laravel::Result<f64> {
    cart.collect_totals().await?;

    let held = cart.get_cart().await?.expect("the facade holds a cart");
    let item = held.items().first().await?.expect("the cart holds its item");

    Ok(item.tax_amount.and_then(|amount| amount.to_f64()).unwrap_or_default())
}

/// `Cart::getCart()->selected_shipping_rate`.
async fn selected_shipping_rate(cart: &Cart) -> laravel::Result<CartShippingRate> {
    let held = cart.get_cart().await?.expect("the facade holds a cart");

    CartShippingRate::query()
        .filter(CartShippingRate::cart_id.eq(held.id))
        .filter(CartShippingRate::method.eq(held.shipping_method.unwrap_or_default()))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("the cart has no selected shipping rate"))
}

/// `$this->setConfig('sales.taxes.calculation.based_on', $basedOn)`.
async fn tax_based_on(based_on: &str) -> laravel::Result<()> {
    set_config(&[("sales.taxes.calculation.based_on", json!(based_on))]).await
}

/// `$this->setConfig(['sales.taxes.calculation.based_on' => ..., 'sales.taxes.categories.shipping' => ...])`.
async fn tax_shipping_based_on(based_on: &str, shipping_tax_category_id: u32) -> laravel::Result<()> {
    set_config(&[
        ("sales.taxes.calculation.based_on", json!(based_on)),
        ("sales.taxes.categories.shipping", json!(shipping_tax_category_id)),
        ("sales.carriers.flatrate.default_rate", json!("50")),
    ])
    .await
}

// An Item Is Taxed Against The Address The Store Is Configured To Use

#[laravel::test]
async fn should_tax_a_stockable_item_against_the_shipping_address(_app: Application) -> laravel::Result<()> {
    tax_based_on("shipping_address").await?;

    let cart =
        cart_billed_to_india_shipped_to_us("simple", &tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?)
            .await?;

    assert_price(10.0, item_tax_after_collecting(&cart).await?, None);

    Ok(())
}

#[laravel::test]
async fn should_tax_an_item_against_the_billing_address_when_the_store_is_set_to_bill(
    _app: Application,
) -> laravel::Result<()> {
    tax_based_on("billing_address").await?;

    let cart =
        cart_billed_to_india_shipped_to_us("simple", &tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?)
            .await?;

    assert_price(20.0, item_tax_after_collecting(&cart).await?, None);

    Ok(())
}

#[laravel::test]
async fn should_tax_a_non_stockable_item_against_the_billing_address_even_when_the_store_ships(
    _app: Application,
) -> laravel::Result<()> {
    tax_based_on("shipping_address").await?;

    let cart =
        cart_billed_to_india_shipped_to_us("virtual", &tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?)
            .await?;

    assert_price(20.0, item_tax_after_collecting(&cart).await?, None);

    Ok(())
}

// A Shipping Tax Category That No Longer Exists

#[laravel::test]
async fn should_collect_totals_when_the_configured_shipping_tax_category_never_existed(
    _app: Application,
) -> laravel::Result<()> {
    let tax_category = tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?;

    tax_shipping_based_on("shipping_address", tax_category.id + 1000).await?;

    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category).await?;

    cart.collect_totals().await?;

    assert_price(
        0.0,
        selected_shipping_rate(&cart)
            .await?
            .tax_amount
            .to_f64()
            .unwrap_or_default(),
        None,
    );

    Ok(())
}

#[laravel::test]
async fn should_take_the_tax_off_the_shipping_rate_once_the_configured_category_has_been_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let tax_category = tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?;

    tax_shipping_based_on("shipping_address", tax_category.id).await?;

    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category).await?;

    cart.collect_totals().await?;

    assert_price(
        5.0,
        selected_shipping_rate(&cart)
            .await?
            .tax_amount
            .to_f64()
            .unwrap_or_default(),
        None,
    );

    TaxCategory::query()
        .filter(TaxCategory::id.eq(tax_category.id))
        .delete()
        .await?;

    cart.collect_totals().await?;

    let shipping_rate = selected_shipping_rate(&cart).await?;

    assert_price(0.0, shipping_rate.tax_amount.to_f64().unwrap_or_default(), None);
    assert_eq!(shipping_rate.applied_tax_rate, None);
    assert_price(
        shipping_rate.price.unwrap_or_default(),
        shipping_rate.price_incl_tax.to_f64().unwrap_or_default(),
        None,
    );

    Ok(())
}

// Shipping Is Taxed Against That Same Configured Address

#[laravel::test]
async fn should_tax_shipping_against_the_shipping_address(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?;

    tax_shipping_based_on("shipping_address", tax_category.id).await?;

    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category).await?;

    cart.collect_totals().await?;

    assert_price(
        5.0,
        selected_shipping_rate(&cart)
            .await?
            .tax_amount
            .to_f64()
            .unwrap_or_default(),
        None,
    );

    Ok(())
}

#[laravel::test]
async fn should_tax_shipping_against_the_billing_address_when_the_store_is_set_to_bill(
    _app: Application,
) -> laravel::Result<()> {
    let tax_category = tax_category_charging(&[("US", 10.0), ("IN", 20.0)]).await?;

    tax_shipping_based_on("billing_address", tax_category.id).await?;

    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category).await?;

    cart.collect_totals().await?;

    assert_price(
        10.0,
        selected_shipping_rate(&cart)
            .await?
            .tax_amount
            .to_f64()
            .unwrap_or_default(),
        None,
    );

    Ok(())
}

// The Tax Events, And When Shipping Tax Stays Quiet

#[laravel::test(app = app_recording_tax_events)]
async fn should_announce_the_items_tax_whether_or_not_any_item_is_taxed(app: Application) -> laravel::Result<()> {
    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category_charging(&[("US", 10.0)]).await?).await?;

    let fired = record(
        &app,
        &[
            "checkout.cart.calculate.items.tax.before",
            "checkout.cart.calculate.items.tax.after",
        ],
    )
    .await;

    cart.calculate_items_tax().await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.calculate.items.tax.before",
            "checkout.cart.calculate.items.tax.after",
        ]
    );

    Ok(())
}

#[laravel::test(app = app_recording_tax_events)]
async fn should_announce_the_shipping_tax_when_there_is_a_rate_and_a_category_to_tax_it_under(
    app: Application,
) -> laravel::Result<()> {
    let tax_category = tax_category_charging(&[("US", 10.0)]).await?;

    tax_shipping_based_on("shipping_address", tax_category.id).await?;

    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category).await?;

    let fired = record(
        &app,
        &[
            "checkout.cart.calculate.shipping.tax.before",
            "checkout.cart.calculate.shipping.tax.after",
        ],
    )
    .await;

    cart.calculate_shipping_tax().await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.calculate.shipping.tax.before",
            "checkout.cart.calculate.shipping.tax.after",
        ]
    );

    Ok(())
}

#[laravel::test(app = app_recording_tax_events)]
async fn should_announce_the_shipping_tax_step_even_where_no_category_is_configured_to_tax_it_under(
    app: Application,
) -> laravel::Result<()> {
    let cart = cart_billed_to_india_shipped_to_us("simple", &tax_category_charging(&[("US", 10.0)]).await?).await?;

    let fired = record(
        &app,
        &[
            "checkout.cart.calculate.shipping.tax.before",
            "checkout.cart.calculate.shipping.tax.after",
        ],
    )
    .await;

    cart.calculate_shipping_tax().await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.calculate.shipping.tax.before",
            "checkout.cart.calculate.shipping.tax.after",
        ]
    );

    Ok(())
}
