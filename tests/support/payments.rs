//! The payment packages the suites install. The core ships no payment method: a suite that places
//! orders installs the two test manual methods (`tests/fixtures/addons/test-payments`, compiled
//! here as a module), as a shop installs the cash on delivery and money transfer plugins.

use laravel::Application;

#[path = "../fixtures/addons/test-payments/src/lib.rs"]
pub mod test_payments;

// Each suite binary compiles this module and uses its own part of it.
#[allow(unused_imports)]
pub use test_payments::{CASH_ON_DELIVERY, MONEY_TRANSFER, TestPaymentsServiceProvider};

/// An application with the test manual methods installed.
pub fn app() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(TestPaymentsServiceProvider);
        })
        .create()
}

/// The code of [`OnlineTestGateway`].
pub const ONLINE: &str = "contract_online";

/// A method paid on the provider's page, as Paynow, Przelewy24 or InPost Pay register theirs: no
/// metadata, so it is never offline.
pub struct OnlineTestGateway;

impl app::payment::gateways::Gateway for OnlineTestGateway {
    fn code(&self) -> &str {
        ONLINE
    }

    fn is_available<'a>(
        &'a self,
        _cart: &'a app::checkout::cart::Cart,
    ) -> app::payment::gateways::GatewayFuture<'a, bool> {
        Box::pin(async { Ok(true) })
    }

    fn listing(&self) -> app::payment::gateways::GatewayFuture<'_, app::payment::gateways::Listing> {
        Box::pin(async {
            Ok(app::payment::gateways::Listing {
                title: "Online Test".to_owned(),
                description: "Paid on the provider's page".to_owned(),
                image: String::new(),
                sort: 1,
            })
        })
    }

    fn checkout_redirect<'a>(
        &'a self,
        order: &'a app::models::sales::Order,
    ) -> app::payment::gateways::GatewayFuture<'a, String> {
        Box::pin(async move { Ok(format!("https://gateway.test/{ONLINE}/{}", order.id)) })
    }
}

/// Registers [`OnlineTestGateway`].
pub struct OnlineTestPackage;

impl laravel::foundation::ServiceProvider for OnlineTestPackage {
    fn register(&self, app: &mut laravel::container::Registrar) {
        app::payment::gateways::register(app, std::sync::Arc::new(OnlineTestGateway));
    }
}

/// An application with the test manual methods and an online method installed.
pub fn app_with_online() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(TestPaymentsServiceProvider);
            providers.add(OnlineTestPackage);
        })
        .create()
}
