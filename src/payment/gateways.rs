//! The payment methods packages add to checkout: the only source of what a cart may pay with.
//! The core registers none of its own.
//!
//! A package registers each of its methods from its service provider's `register`, after the
//! storefront's provider has set up the registry in `config`, whatever order the providers are
//! added in:
//!
//! ```no_run
//! # use std::sync::Arc;
//! # use laravel::container::Registrar;
//! # fn register(app: &mut Registrar, method: Arc<dyn rusty_register::payment::gateways::Gateway>) {
//! rusty_register::payment::gateways::register(app, method);
//! # }
//! ```
//!
//! Checkout lists a registered method while [`Gateway::is_available`] holds, accepts it as the
//! cart's payment only then, checks it again before the order is placed, places the order and
//! calls [`Gateway::checkout_redirect`] in the placement's transaction, and sends the shopper to
//! the URL it returns. A method paid outside the store returns the standard confirmation
//! (`shop.checkout.onepage.success`), for which checkout flashes the order. Settling the payment is
//! the package's own work, through the public sales operations.
//!
//! What a package declares about its method besides (its default title, whether it is paid
//! offline and may take the admin's manual orders, its instructions) is its metadata: see
//! [`crate::payment`].

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock};

use laravel::container::Registrar;
use laravel::time::Timestamp;

use crate::checkout::cart::Cart;
use crate::models::sales::Order;

/// A future a [`Gateway`] returns.
pub type GatewayFuture<'a, T> = Pin<Box<dyn Future<Output = laravel::Result<T>> + Send + 'a>>;

/// A payment method a package adds to checkout.
pub trait Gateway: Send + Sync + 'static {
    /// The code the cart and the order's payment store, unique among the methods.
    fn code(&self) -> &str;

    /// Whether the visitor's cart may pay with the method now: the method is enabled and
    /// configured, and accepts the cart.
    fn is_available<'a>(&'a self, cart: &'a Cart) -> GatewayFuture<'a, bool>;

    /// How checkout presents the method.
    fn listing(&self) -> GatewayFuture<'_, Listing>;

    /// Where the shopper goes to pay for the order placed from their cart. Checkout calls it in
    /// the transaction that placed the order, and again with the same order when the shopper
    /// submits that cart once more, so it must give the same payment for the same order.
    fn checkout_redirect<'a>(&'a self, order: &'a Order) -> GatewayFuture<'a, String>;
}

/// A method as checkout lists it, the shape of `Payment::getPaymentMethods()`'s entries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing {
    pub title: String,
    pub description: String,
    pub image: String,
    pub sort: i64,
}

/// One try at paying an order, as the package that made it recorded it. It is information for an
/// integration, never a proof of payment: that is a posted transaction.
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt {
    /// Unique among the attempts of the shop, e.g. `paynow_12`.
    pub id: String,
    /// The package's own word for where the attempt stands.
    pub state: String,
    pub operator_id: Option<String>,
    pub created_at: Timestamp,
}

/// Reads the attempts at paying the order of the id, oldest first.
pub type AttemptReader = fn(u32) -> GatewayFuture<'static, Vec<Attempt>>;

/// The registered methods of one application.
#[derive(Default)]
pub struct Gateways {
    methods: RwLock<Vec<Arc<dyn Gateway>>>,
    attempts: RwLock<Vec<(&'static str, AttemptReader)>>,
}

impl Gateways {
    /// Adds the method, replacing one registered earlier under its code.
    pub fn add(&self, gateway: Arc<dyn Gateway>) {
        let mut methods = self.methods.write().unwrap_or_else(PoisonError::into_inner);

        methods.retain(|method| method.code() != gateway.code());
        methods.push(gateway);
    }

    /// The method registered under the code.
    pub fn find(&self, code: &str) -> Option<Arc<dyn Gateway>> {
        self.methods
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|method| method.code() == code)
            .cloned()
    }

    /// Adds the reader of a provider's attempts, replacing its earlier one.
    pub fn add_attempts(&self, provider: &'static str, reader: AttemptReader) {
        let mut readers = self.attempts.write().unwrap_or_else(PoisonError::into_inner);

        readers.retain(|(registered, _)| *registered != provider);
        readers.push((provider, reader));
    }

    /// Every registered method, in the order they were registered.
    pub fn all(&self) -> Vec<Arc<dyn Gateway>> {
        self.methods.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Registers a payment method from a service provider's `register`.
///
/// # Panics
///
/// Panics when the application does not install [`crate::RustyRegisterServiceProvider`].
pub fn register(app: &Registrar, gateway: Arc<dyn Gateway>) {
    app.config()
        .get::<Gateways>()
        .expect("RustyRegisterServiceProvider sets up the payment gateways")
        .add(gateway);
}

/// Registers the reader of the attempts a payment package keeps in its own tables, so that the REST
/// API can tell an integration about them.
///
/// # Panics
///
/// Panics when the application does not install [`crate::RustyRegisterServiceProvider`].
pub fn register_attempts(app: &Registrar, provider: &'static str, reader: AttemptReader) {
    app.config()
        .get::<Gateways>()
        .expect("RustyRegisterServiceProvider sets up the payment gateways")
        .add_attempts(provider, reader);
}

/// Every attempt at paying the order that packages recorded, with its provider, oldest first.
pub async fn attempts(order_id: u32) -> laravel::Result<Vec<(&'static str, Attempt)>> {
    let readers = laravel::config()
        .get::<Gateways>()
        .map(|gateways| gateways.attempts.read().unwrap_or_else(PoisonError::into_inner).clone())
        .unwrap_or_default();
    let mut found = Vec::new();
    for (provider, reader) in readers {
        found.extend(reader(order_id).await?.into_iter().map(|attempt| (provider, attempt)));
    }
    found.sort_by_key(|(_, attempt)| attempt.created_at);
    Ok(found)
}

/// The method registered under the code in the current application.
pub fn find(code: &str) -> Option<Arc<dyn Gateway>> {
    laravel::config().get::<Gateways>()?.find(code)
}

/// Every method registered in the current application.
pub fn all() -> Vec<Arc<dyn Gateway>> {
    laravel::config()
        .get::<Gateways>()
        .map(Gateways::all)
        .unwrap_or_default()
}
