//! Package-owned shipping methods supported by checkout and the shipping-method listing.
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::config::Config;
use laravel::numeric::Decimal;

use super::ShippingMethod;
use crate::checkout::cart::Cart;
use crate::models::checkout::CartShippingRate;

pub type CarrierFuture<'a, T> = Pin<Box<dyn Future<Output = laravel::Result<T>> + Send + 'a>>;

pub trait ShippingCarrier: Send + Sync + 'static {
    fn code(&self) -> &str;
    fn listing(&self) -> CarrierFuture<'_, Option<ShippingMethod>>;
    /// Gross merchandise after discounts, in the base currency of the current quote.
    fn calculate_for<'a>(&'a self, cart: &'a Cart, _goods: &'a Decimal) -> CarrierFuture<'a, Option<CartShippingRate>> {
        self.calculate(cart)
    }
    fn calculate<'a>(&'a self, cart: &'a Cart) -> CarrierFuture<'a, Option<CartShippingRate>>;
}

#[derive(Clone, Default)]
struct Carriers(Vec<Arc<dyn ShippingCarrier>>);

/// Register a package carrier while configuring the application.
pub fn register(config: &mut Config, carrier: Arc<dyn ShippingCarrier>) {
    if config.get::<Carriers>().is_none() {
        config.set(Carriers::default());
    }
    let entries = &mut config.section_mut::<Carriers>().0;
    entries.retain(|entry| entry.code() != carrier.code());
    entries.push(carrier);
}

pub(super) fn all() -> Vec<Arc<dyn ShippingCarrier>> {
    laravel::config()
        .get::<Carriers>()
        .map(|carriers| carriers.0.clone())
        .unwrap_or_default()
}

#[derive(Clone)]
struct AllowedCarriers(Vec<String>);

/// Restrict this application to a set of carrier codes, including built-ins.
pub fn allow_only(config: &mut Config, codes: &[&str]) {
    config.set(AllowedCarriers(codes.iter().map(|code| (*code).to_owned()).collect()));
}

pub(super) fn allowed(code: &str) -> bool {
    laravel::config()
        .get::<AllowedCarriers>()
        .is_none_or(|list| list.0.iter().any(|entry| entry == code))
}
