//! The contract between checkout and the payment methods packages register through
//! `payment::gateways`: listing, server-side selection, one order per cart, and the redirect the
//! package gives for it. Two providers register methods, as two installed packages would — the
//! shape Paynow, Przelewy24 and InPost Pay register theirs in — beside the manual methods.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use app::checkout::cart::Cart;
use app::models::checkout::{Cart as CartModel, CartPayment};
use app::models::sales::Order;
use app::payment::gateways::{self, Gateway, GatewayFuture, Listing};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::merge;
use crate::support::product::create_simple_product;
use crate::support::route;
use crate::support::shop::Shopper;

/// A package method that records the orders checkout hands it.
struct ContractGateway {
    code: &'static str,
    available: bool,
    redirects: Arc<Mutex<Vec<u32>>>,
}

impl Gateway for ContractGateway {
    fn code(&self) -> &str {
        self.code
    }

    fn is_available<'a>(&'a self, _cart: &'a Cart) -> GatewayFuture<'a, bool> {
        Box::pin(async move { Ok(self.available) })
    }

    fn listing(&self) -> GatewayFuture<'_, Listing> {
        Box::pin(async move {
            Ok(Listing {
                title: format!("{} title", self.code),
                description: format!("{} description", self.code),
                image: format!("https://example.test/{}.png", self.code),
                sort: 5,
            })
        })
    }

    fn checkout_redirect<'a>(&'a self, order: &'a Order) -> GatewayFuture<'a, String> {
        Box::pin(async move {
            self.redirects
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(order.id);

            Ok(format!("https://gateway.test/{}/{}", self.code, order.id))
        })
    }
}

/// What the test's packages recorded.
#[derive(Clone, Default)]
struct Recorded {
    redirects: Arc<Mutex<Vec<u32>>>,
    registrations: Arc<AtomicUsize>,
}

/// The first package: one method it offers and one it has switched off.
struct FirstPackage(Recorded);

impl ServiceProvider for FirstPackage {
    fn register(&self, app: &mut Registrar) {
        self.0.registrations.fetch_add(1, Ordering::SeqCst);

        for (code, available) in [("contract_redirect", true), ("contract_off", false)] {
            gateways::register(
                app,
                Arc::new(ContractGateway {
                    code,
                    available,
                    redirects: Arc::clone(&self.0.redirects),
                }),
            );
        }
    }
}

/// The second package, installed beside the first.
struct SecondPackage(Recorded);

impl ServiceProvider for SecondPackage {
    fn register(&self, app: &mut Registrar) {
        self.0.registrations.fetch_add(1, Ordering::SeqCst);

        gateways::register(
            app,
            Arc::new(ContractGateway {
                code: "contract_other",
                available: true,
                redirects: Arc::clone(&self.0.redirects),
            }),
        );
    }
}

static LISTING: LazyLock<Recorded> = LazyLock::new(Recorded::default);
static PLACING: LazyLock<Recorded> = LazyLock::new(Recorded::default);
static BUYING_NOW: LazyLock<Recorded> = LazyLock::new(Recorded::default);
static SWITCHING: LazyLock<Recorded> = LazyLock::new(Recorded::default);
static UNAVAILABLE: LazyLock<Recorded> = LazyLock::new(Recorded::default);

fn app_listing() -> Application {
    app_with_packages(&LISTING)
}

fn app_placing() -> Application {
    app_with_packages(&PLACING)
}

fn app_buying_now() -> Application {
    app_with_packages(&BUYING_NOW)
}

fn app_switching() -> Application {
    app_with_packages(&SWITCHING)
}

fn app_unavailable() -> Application {
    app_with_packages(&UNAVAILABLE)
}

fn app_with_packages(recorded: &Recorded) -> Application {
    let (first, second) = (recorded.clone(), recorded.clone());

    app::testing::configure()
        .with_providers(move |providers| {
            providers.add(FirstPackage(first.clone()));
            providers.add(SecondPackage(second.clone()));
            // The manual methods, as a shop installs them beside the online ones.
            providers.add(crate::support::payments::TestPaymentsServiceProvider);
        })
        .create()
}

fn app_checkout_documents() -> Application {
    app_with_packages(&Recorded::default())
}

#[laravel::test(app=app_checkout_documents)]
async fn checkout_document_versions_at_the_top_level_reach_registered_payment_gateways(
    app: Application,
) -> laravel::Result<()> {
    use app::cms::documents;
    use app::models::cms::{Page, PageTranslation};
    use laravel::model::create;
    let page = Page::factory().create().await?;
    page.channels().sync([1_u32]).await?;
    create!(PageTranslation::factory(){cms_page_id:page.id,locale:"en",url_key:"checkout-policy",page_title:"Checkout policy"}).await?;
    documents::assign(1, "policy", page.id, true).await?;
    let required = documents::required(1, "en").await?;
    let shopper = Shopper::new(&app);
    let cart_id = shopper
        .prepare_cart_for_checkout(
            create_simple_product(json!({})).await?,
            json!({}),
            "free_free",
            Some("contract_other"),
            1,
        )
        .await?;
    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_unprocessable();
    shopper
        .post_json(
            route("shop.checkout.onepage.orders.store"),
            json!({"document_locale":"en","accepted_document_versions":[required[0].version.id]}),
        )
        .await
        .assert_ok();
    let order = Order::query()
        .filter(Order::cart_id.eq(cart_id as i32))
        .first()
        .await?
        .unwrap();
    let saved = documents::for_order(order.id).await?;
    assert_eq!(saved[0].version_id, required[0].version.id);
    assert_eq!(saved[0].content["page_title"], "Checkout policy");
    assert_eq!(
        saved[0].accepted_at,
        documents::for_cart(cart_id).await?.unwrap().accepted_at
    );
    Ok(())
}

fn listed_codes(methods: &Value) -> Vec<String> {
    methods["payment_methods"]
        .as_array()
        .map(|methods| {
            methods
                .iter()
                .filter_map(|method| method["method"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[laravel::test(app = app_listing)]
async fn checkout_lists_and_accepts_only_the_available_registered_methods(app: Application) -> laravel::Result<()> {
    let recorded = &*LISTING;
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some("cashondelivery"), 1)
        .await?;

    let methods = shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await;
    methods.assert_ok();

    let codes = listed_codes(&methods.json());
    assert!(codes.contains(&"contract_redirect".to_owned()), "{codes:?}");
    assert!(codes.contains(&"contract_other".to_owned()), "{codes:?}");
    assert!(codes.contains(&"cashondelivery".to_owned()), "{codes:?}");
    assert!(!codes.contains(&"contract_off".to_owned()), "{codes:?}");

    for refused in ["contract_off", "contract_missing"] {
        shopper
            .post_json(
                route("shop.checkout.onepage.payment_methods.store"),
                json!({ "payment": { "method": refused } }),
            )
            .await
            .assert_status(403);
    }

    shopper
        .post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            json!({ "payment": { "method": "contract_redirect" } }),
        )
        .await
        .assert_ok();

    let cart = shopper
        .cart_facade()
        .await?
        .get_cart()
        .await?
        .expect("the shopper has a cart");
    let payment = CartPayment::query()
        .filter(CartPayment::cart_id.eq(cart.id))
        .first()
        .await?
        .expect("the cart has a payment");
    assert_eq!(payment.method, "contract_redirect");
    assert_eq!(payment.method_title.as_deref(), Some("contract_redirect title"));
    assert_eq!(recorded.registrations.load(Ordering::SeqCst), 2);

    Ok(())
}

#[laravel::test(app = app_placing)]
async fn a_registered_method_places_one_order_and_sends_the_shopper_to_its_gateway(
    app: Application,
) -> laravel::Result<()> {
    let recorded = &*PLACING;
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some("contract_other"), 1)
        .await?;

    let place = || shopper.post_json(route("shop.checkout.onepage.orders.store"), json!({}));
    let (first, second) = tokio::join!(place(), place());

    let orders = Order::query().filter(Order::cart_id.eq(cart_id as i32)).get().await?;
    assert_eq!(orders.len(), 1, "two submissions of one cart place one order");
    let order = &orders[0];
    let gateway_url = format!("https://gateway.test/contract_other/{}", order.id);

    for response in [&first, &second] {
        response.assert_ok();
        let url = response.json()["data"]["redirect_url"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert!(
            url == gateway_url || url == route("shop.checkout.cart.index"),
            "a submission ends on the gateway of the one order or on the emptied cart: {url}"
        );
    }

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PENDING));
    app.assert_database_has(
        "order_payment",
        json!({ "order_id": order.id, "method": "contract_other" }),
    )
    .await;
    app.assert_database_has("cart", json!({ "id": cart_id, "is_active": false }))
        .await;

    let redirects = recorded
        .redirects
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(
        !redirects.is_empty() && redirects.iter().all(|id| *id == order.id),
        "{redirects:?}"
    );

    Ok(())
}

#[laravel::test(app = app_buying_now)]
async fn a_buy_now_order_reaches_its_gateway_with_the_buy_now_token(app: Application) -> laravel::Result<()> {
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
            json!({ "payment": { "method": "contract_other" } }),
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
    let redirect_url = placed.json()["data"]["redirect_url"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let (gateway_url, query) = redirect_url
        .split_once("?buy_now=")
        .expect("the redirect carries the buy now token");
    assert_eq!(gateway_url, format!("https://gateway.test/contract_other/{}", order.id));
    assert_eq!(
        shopper.parse_buy_now_token(Some(&app::support::routes::urldecode(query))),
        Some(cart_id)
    );

    Ok(())
}

#[laravel::test(app = app_switching)]
async fn an_order_placed_through_one_method_is_not_handed_to_another(app: Application) -> laravel::Result<()> {
    let recorded = &*SWITCHING;
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some("contract_other"), 1)
        .await?;
    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_ok();

    // The cart comes back to checkout with another method, as when a second integration placed
    // its order while the shopper still had the page open.
    update!(CartModel::query().filter(CartModel::id.eq(cart_id)) { is_active: true }).await?;
    update!(CartPayment::query().filter(CartPayment::cart_id.eq(cart_id)) { method: "contract_redirect" }).await?;

    let resubmitted = shopper
        .send(
            shopper
                .post(route("shop.checkout.onepage.orders.store"))
                .json(json!({}))
                .with_session(json!({ "cart": { "id": cart_id } })),
        )
        .await;
    resubmitted.assert_ok();
    assert_eq!(
        resubmitted.json()["data"]["redirect_url"],
        route("shop.checkout.cart.index")
    );

    let orders = Order::query().filter(Order::cart_id.eq(cart_id as i32)).get().await?;
    assert_eq!(orders.len(), 1);
    app.assert_database_has(
        "order_payment",
        json!({ "order_id": orders[0].id, "method": "contract_other" }),
    )
    .await;
    assert_eq!(
        recorded.redirects.lock().unwrap_or_else(PoisonError::into_inner).len(),
        1,
        "only the method that placed the order was asked for a redirect"
    );

    Ok(())
}

#[laravel::test(app = app_unavailable)]
async fn an_unavailable_method_never_reaches_its_gateway(app: Application) -> laravel::Result<()> {
    let recorded = &*UNAVAILABLE;
    let shopper = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", Some("contract_redirect"), 1)
        .await?;

    // A method that is registered but never available, set on the cart by its own package (as
    // one that places orders from its own callback does), with the checkout page still open.
    update!(CartPayment::query().filter(CartPayment::cart_id.eq(cart_id)) { method: "contract_off" }).await?;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!({}))
        .await
        .assert_status(409)
        .assert_json_path("cart.payment_method", "contract_off");

    app.assert_database_missing("orders", json!({ "cart_id": cart_id }))
        .await;
    assert!(
        recorded
            .redirects
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );

    Ok(())
}

#[laravel::test]
async fn an_application_without_packages_lists_no_registered_method(_app: Application) -> laravel::Result<()> {
    assert!(gateways::all().is_empty());
    assert!(gateways::find("contract_redirect").is_none());

    Ok(())
}
