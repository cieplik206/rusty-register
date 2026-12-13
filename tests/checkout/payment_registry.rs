//! Checkout over the payment registry alone: a core without payment packages offers nothing and
//! places nothing, the two manual methods (installed as the test add-on) follow the agreed
//! contract, a method switched off or forged is refused, and `is_available` sees the cart's
//! currency. The core has no built-in method to fall back on.

use std::sync::{Arc, PoisonError};

use app::checkout::cart::Cart;
use app::models::checkout::{Cart as CartModel, CartPayment};
use app::models::sales::{Invoice, Order};
use app::payment::gateways::{self, Gateway, GatewayFuture, Listing};
use app::support::core::config;
use app::support::translator::trans;
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::merge;
use crate::support::payments::{CASH_ON_DELIVERY, MONEY_TRANSFER};
use crate::support::product::{create_simple_product, create_virtual_product};
use crate::support::route;
use crate::support::set_config;
use crate::support::shop::Shopper;

fn listed(methods: &Value) -> Vec<String> {
    methods["payment_methods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|method| method["method"].as_str().map(str::to_owned))
        .collect()
}

async fn cart_payment(cart_id: u32) -> laravel::Result<Option<CartPayment>> {
    CartPayment::query()
        .filter(CartPayment::cart_id.eq(cart_id))
        .first()
        .await
}

// A core without payment packages

#[laravel::test]
async fn a_core_without_payment_packages_offers_and_places_no_method(app: Application) -> laravel::Result<()> {
    assert!(gateways::all().is_empty());
    assert!(config::get("payment_methods").is_none(), "the core declares no method");
    for code in [
        CASH_ON_DELIVERY,
        MONEY_TRANSFER,
        "stripe",
        "paypal_standard",
        "paypal_smart_button",
    ] {
        assert!(app::payment::metadata(code).is_none(), "{code}");
        assert!(!app::payment::is_offline(code), "{code}");
    }

    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(CASH_ON_DELIVERY), 1)
        .await?;

    let methods = shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await;
    methods.assert_ok();
    assert!(listed(&methods.json()).is_empty(), "{}", methods.json());

    for forged in [CASH_ON_DELIVERY, MONEY_TRANSFER, "paypal_smart_button"] {
        shopper
            .post_json(
                route("shop.checkout.onepage.payment_methods.store"),
                json!({ "payment": { "method": forged } }),
            )
            .await
            .assert_status(403);
    }
    assert!(cart_payment(cart_id).await?.is_none());

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_status(500)
        .assert_json_path("message", trans("shop::app.checkout.cart.specify-payment-method", &[]));
    app.assert_database_missing("orders", json!({ "cart_id": cart_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_cart_left_with_a_removed_method_places_no_order(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", None, 1)
        .await?;

    // Chosen while its package was installed; the package is gone now.
    laravel::model::create!(CartPayment {
        method: CASH_ON_DELIVERY.to_owned(),
        method_title: Some("Cash On Delivery".to_owned()),
        cart_id: Some(cart_id),
    })
    .await?;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_status(500);
    app.assert_database_missing("orders", json!({ "cart_id": cart_id }))
        .await;

    Ok(())
}

// The two manual methods

#[laravel::test(app = crate::support::payments::app)]
async fn the_manual_methods_are_listed_by_their_metadata(app: Application) -> laravel::Result<()> {
    for (code, title, field) in [
        (CASH_ON_DELIVERY, "Cash On Delivery", "instructions"),
        (MONEY_TRANSFER, "Money Transfer", "mailing_address"),
    ] {
        assert!(app::payment::is_offline(code));
        let metadata = app::payment::metadata(code).expect("the package declares its method");
        assert_eq!(metadata["title"], title);
        assert_eq!(metadata["offline"], true);
        assert_eq!(metadata["instructions_field"], field);
        assert!(metadata.get("class").is_none());
    }

    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(CASH_ON_DELIVERY), 1)
        .await?;
    let methods = shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await;
    methods.assert_ok();
    let methods = methods.json();
    assert_eq!(listed(&methods), [CASH_ON_DELIVERY, MONEY_TRANSFER]);
    assert_eq!(methods["payment_methods"][0]["method_title"], "Cash On Delivery");
    assert_eq!(methods["payment_methods"][1]["method_title"], "Money Transfer");

    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn cash_on_delivery_is_refused_for_a_cart_it_does_not_accept(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_virtual_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(MONEY_TRANSFER), 1)
        .await?;

    let address = shopper.storefront_address(json!({}));
    let methods = shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": merge(address, json!({ "use_for_shipping": true })) }),
        )
        .await;
    methods.assert_ok();
    assert_eq!(listed(&methods.json()["data"]), [MONEY_TRANSFER]);

    shopper
        .post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            json!({ "payment": { "method": CASH_ON_DELIVERY } }),
        )
        .await
        .assert_status(403);
    assert_eq!(
        cart_payment(cart_id).await?.map(|payment| payment.method).as_deref(),
        Some(MONEY_TRANSFER)
    );

    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn a_manual_order_ends_on_the_standard_confirmation(app: Application) -> laravel::Result<()> {
    // Invoicing at placement is the package's work now: the core invoices nothing on its own.
    set_config(&[
        ("sales.payment_methods.cashondelivery.generate_invoice", json!("1")),
        (
            "sales.payment_methods.cashondelivery.instructions",
            json!("Pay the courier."),
        ),
    ])
    .await?;

    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(CASH_ON_DELIVERY), 1)
        .await?;
    assert_eq!(
        cart_payment(cart_id)
            .await?
            .and_then(|payment| payment.method_title)
            .as_deref(),
        Some("Cash On Delivery")
    );

    let placed = shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await;
    placed.assert_ok();

    let order = Order::query()
        .filter(Order::cart_id.eq(cart_id as i32))
        .first()
        .await?
        .expect("the cart became an order");
    placed
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.checkout.onepage.success"));
    assert_eq!(placed.session("order_id").cloned(), Some(json!(order.id)));

    app.assert_database_has(
        "order_payment",
        json!({ "order_id": order.id, "method": CASH_ON_DELIVERY, "method_title": "Cash On Delivery" }),
    )
    .await;
    app.assert_database_has("cart", json!({ "id": cart_id, "is_active": false }))
        .await;
    assert!(
        Invoice::query()
            .filter(Invoice::order_id.eq(Some(order.id)))
            .first()
            .await?
            .is_none(),
        "the core no longer invoices an order when it is placed"
    );

    let details = app::payment::additional_details(CASH_ON_DELIVERY).await?;
    assert_eq!(details["value"], "Pay the courier.");
    assert_eq!(
        details["title"],
        trans("admin::app.configuration.index.sales.payment-methods.instructions", &[])
    );

    let confirmation = shopper.send(shopper.get(route("shop.checkout.onepage.success"))).await;
    confirmation.assert_ok();
    assert!(
        confirmation.text().contains(&order.increment_id),
        "the confirmation shows the flashed order"
    );

    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn concurrent_submissions_of_a_manual_cart_place_one_order(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(MONEY_TRANSFER), 1)
        .await?;

    let place = || shopper.post_json(route("shop.checkout.onepage.orders.store"), json!({}));
    let (first, second) = tokio::join!(place(), place());
    first.assert_ok();
    second.assert_ok();

    let orders = Order::query().filter(Order::cart_id.eq(cart_id as i32)).get().await?;
    assert_eq!(orders.len(), 1, "two submissions of one cart place one order");
    app.assert_database_has(
        "order_payment",
        json!({ "order_id": orders[0].id, "method": MONEY_TRANSFER }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn a_buy_now_manual_order_ends_on_the_confirmation(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    let added = shopper
        .add_product_to_cart(product.id, 1, json!({ "is_buy_now": 1 }))
        .await;
    added.assert_ok();
    let cart_id = added.json()["data"]["id"].as_u64().expect("the buy now cart has an id") as u32;
    let token = shopper.buy_now_token(cart_id)?;
    let address = shopper.storefront_address(json!({}));

    for (name, data) in [
        (
            "shop.checkout.onepage.addresses.store",
            json!({ "billing": merge(address.clone(), json!({ "use_for_shipping": true })), "shipping": address }),
        ),
        (
            "shop.checkout.onepage.shipping_methods.store",
            json!({ "shipping_method": "free_free" }),
        ),
        (
            "shop.checkout.onepage.payment_methods.store",
            json!({ "payment": { "method": CASH_ON_DELIVERY } }),
        ),
    ] {
        shopper
            .post_json(route(name), merge(json!({ "buy_now": token }), data))
            .await
            .assert_ok();
    }

    let placed = shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({ "buy_now": token }))
        .await;
    placed.assert_ok();

    let order = Order::query()
        .filter(Order::cart_id.eq(cart_id as i32))
        .first()
        .await?
        .expect("the buy now cart became an order");
    placed.assert_json_path("data.redirect_url", route("shop.checkout.onepage.success"));
    assert_eq!(placed.session("order_id").cloned(), Some(json!(order.id)));

    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn a_method_switched_off_is_neither_listed_nor_chosen_nor_placed(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(CASH_ON_DELIVERY), 1)
        .await?;

    // Switched off while the shopper still has the page open.
    set_config(&[("sales.payment_methods.cashondelivery.active", json!("0"))]).await?;

    let methods = shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await;
    methods.assert_ok();
    assert_eq!(listed(&methods.json()), [MONEY_TRANSFER]);

    // The method stays on the cart from before; the order is checked again and refused.
    update!(CartPayment::query().filter(CartPayment::cart_id.eq(cart_id)) { method: CASH_ON_DELIVERY }).await?;
    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_status(500)
        .assert_json_path("message", trans("shop::app.checkout.cart.specify-payment-method", &[]));
    app.assert_database_missing("orders", json!({ "cart_id": cart_id }))
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            json!({ "payment": { "method": CASH_ON_DELIVERY } }),
        )
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn a_forged_method_is_refused_and_keeps_the_chosen_one(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some(MONEY_TRANSFER), 1)
        .await?;

    for forged in [
        json!("stripe"),
        json!("paypal_standard"),
        json!("paypal_smart_button"),
        json!("payment_methods.moneytransfer"),
        json!(""),
        json!(7),
    ] {
        shopper
            .post_json(
                route("shop.checkout.onepage.payment_methods.store"),
                json!({ "payment": { "method": forged } }),
            )
            .await
            .assert_status(403);
    }

    let payment = cart_payment(cart_id).await?.expect("the cart keeps its payment");
    assert_eq!(payment.method, MONEY_TRANSFER);
    assert_eq!(payment.method_title.as_deref(), Some("Money Transfer"));

    Ok(())
}

// `is_available` sees the cart

/// The currency [`EuroOnly`] accepts, as a package reads its "accepted currencies" setting.
static ACCEPTED_CURRENCY: std::sync::RwLock<&'static str> = std::sync::RwLock::new("EUR");

/// A method of a package that only accepts carts in its accepted currency (euros at first), as
/// one checking its accepted currencies does.
struct EuroOnly;

impl Gateway for EuroOnly {
    fn code(&self) -> &str {
        "contract_euro"
    }

    fn is_available<'a>(&'a self, cart: &'a Cart) -> GatewayFuture<'a, bool> {
        Box::pin(async move {
            Ok(cart
                .get_cart()
                .await?
                .and_then(|model| model.cart_currency_code)
                .is_some_and(|code| code == *ACCEPTED_CURRENCY.read().unwrap_or_else(PoisonError::into_inner)))
        })
    }

    fn listing(&self) -> GatewayFuture<'_, Listing> {
        Box::pin(async {
            Ok(Listing {
                title: "Euro only".to_owned(),
                ..Listing::default()
            })
        })
    }

    fn checkout_redirect<'a>(&'a self, order: &'a Order) -> GatewayFuture<'a, String> {
        Box::pin(async move { Ok(format!("https://gateway.test/euro/{}", order.id)) })
    }
}

struct EuroPackage;

impl ServiceProvider for EuroPackage {
    fn register(&self, app: &mut Registrar) {
        gateways::register(app, Arc::new(EuroOnly));
    }
}

fn app_with_euro() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(EuroPackage);
        })
        .create()
}

#[laravel::test(app = app_with_euro)]
async fn a_method_accepting_another_currency_is_neither_listed_nor_placed(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;
    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some("contract_euro"), 1)
        .await?;
    let cart = CartModel::find_or_fail(cart_id).await?;
    assert_ne!(cart.cart_currency_code.as_deref(), Some("EUR"));
    assert!(
        cart_payment(cart_id).await?.is_none(),
        "refused for a cart in another currency"
    );

    let shipping = json!({ "shipping_method": "free_free" });
    let methods = shopper
        .post_json(route("shop.checkout.onepage.shipping_methods.store"), shipping.clone())
        .await;
    assert!(listed(&methods.json()).is_empty());

    // The package now accepts the cart's currency.
    let currency: &'static str = cart.cart_currency_code.clone().expect("the cart has a currency").leak();
    *ACCEPTED_CURRENCY.write().unwrap_or_else(PoisonError::into_inner) = currency;
    let methods = shopper
        .post_json(route("shop.checkout.onepage.shipping_methods.store"), shipping)
        .await;
    assert_eq!(listed(&methods.json()), ["contract_euro"]);

    Ok(())
}

#[derive(Default)]
struct Recorded(std::sync::Mutex<Vec<(u32, String, String)>>);

impl Gateway for Recorded {
    fn code(&self) -> &str {
        "recorded"
    }
    fn is_available<'a>(&'a self, _: &'a Cart) -> GatewayFuture<'a, bool> {
        Box::pin(async { Ok(true) })
    }
    fn listing(&self) -> GatewayFuture<'_, Listing> {
        Box::pin(async {
            Ok(Listing {
                title: "Recorded".into(),
                ..Listing::default()
            })
        })
    }
    fn checkout_redirect<'a>(&'a self, order: &'a Order) -> GatewayFuture<'a, String> {
        Box::pin(async move {
            self.0.lock().unwrap().push((
                order.id,
                order.grand_total.as_ref().unwrap().normalized().to_string(),
                order.order_currency_code.clone().unwrap(),
            ));
            Ok(route("shop.checkout.onepage.success"))
        })
    }
}
struct Recorder(Arc<Recorded>);
impl ServiceProvider for Recorder {
    fn register(&self, app: &mut Registrar) {
        gateways::register(app, self.0.clone());
    }
}

static RECORDS: std::sync::OnceLock<Arc<Recorded>> = std::sync::OnceLock::new();
fn app_with_recorder() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(Recorder(RECORDS.get_or_init(Arc::default).clone()));
        })
        .create()
}

#[laravel::test(app = app_with_recorder)]
async fn stale_reviews_never_reach_the_gateway(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({"price":{"float_value":40}})).await?;
    let id = shopper
        .prepare_cart_for_checkout(product, json!({}), "flatrate_flatrate", Some("recorded"), 1)
        .await?;
    let review = shopper.get_json(route("shop.checkout.onepage.summary")).await.json();
    let version = &review["data"]["quote_version"];
    let item = CartModel::find_or_fail(id).await?.items().first().await?.unwrap();
    shopper
        .put_json(
            route("shop.api.checkout.cart.update"),
            json!({"qty":{item.id.to_string():2}}),
        )
        .await
        .assert_ok();
    let submit = |v: Value| shopper.post_json(route("shop.checkout.onepage.orders.store"), json!({"quote_version":v}));
    let conflict = submit(version.clone()).await;
    conflict.assert_status(409).assert_json_path("cart.grand_total", 100.0);
    set_config(&[("sales.carriers.flatrate.default_rate", json!("12"))]).await?;
    let changed = submit(conflict.json()["cart"]["quote_version"].clone()).await;
    changed.assert_status(409).assert_json_path("cart.grand_total", 104.0);
    let confirmed = changed.json()["cart"]["quote_version"].clone();
    set_config(&[("sales.carriers.flatrate.active", json!("0"))]).await?;
    submit(confirmed.clone())
        .await
        .assert_status(409)
        .assert_json_path("cart.charge_is_current", false);
    app.assert_database_count("orders", 0).await;
    let calls = &RECORDS.get().unwrap().0;
    assert!(calls.lock().unwrap().is_empty());

    set_config(&[("sales.carriers.flatrate.active", json!("1"))]).await?;
    submit(confirmed.clone())
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true);
    submit(confirmed).await.assert_ok();
    let orders = Order::query().filter(Order::cart_id.eq(id as i32)).get().await?;
    assert_eq!(orders.len(), 1);
    let currency = changed.json()["cart"]["cart_currency_code"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(*calls.lock().unwrap(), [(orders[0].id, "104".to_owned(), currency)]);
    Ok(())
}
