//! Payment in the core: the methods packages register in [`gateways`], what each package declares
//! about its method under `config('payment_methods.<code>')`, and what checkout, the admin's
//! manual orders and the order pages read from both.
//!
//! The core ships no payment method of its own. The registry is the only source of what a cart
//! may pay with: a method is listed, accepted and placed only while a package has registered it
//! and its [`gateways::Gateway::is_available`] holds for the cart. An application without payment
//! packages offers no method at all.
//!
//! # Metadata
//!
//! A package may declare its method in its service provider's `boot`, through
//! [`crate::support::core::config::set`]:
//!
//! ```no_run
//! # fn boot() {
//! rusty_register::support::core::config::set(
//!     "payment_methods.cashondelivery",
//!     serde_json::json!({
//!         "title": "Cash On Delivery",
//!         "offline": true,
//!         "instructions_field": "instructions",
//!         "instructions_title": "admin::app.configuration.index.sales.payment-methods.instructions",
//!     }),
//! );
//! # }
//! ```
//!
//! - `title`: the default of `sales.payment_methods.<code>.title`, which order pages and emails
//!   show.
//! - `offline: true`: the method is paid outside the store (on delivery, by transfer). Only a
//!   method that is registered *and* declared offline takes the orders an admin places from the
//!   panel; an online method is never offered there.
//! - `instructions_field`: the field of `sales.payment_methods.<code>` holding what the shopper is
//!   told under the method on the order page and in the confirmation (e.g. `instructions` or
//!   `mailing_address`).
//! - `instructions_title`: the translation key those instructions are titled with.
//!
//! The metadata never makes a method available on its own, and carries no `class`.

pub mod gateways;
pub mod methods;

use std::cmp::Ordering;

use serde_json::{Map, Value, json};

use crate::checkout::cart::Cart;
use crate::product::data::{is_empty, to_number};
use crate::support::core::{self, config};
use crate::support::translator::trans;

/// The translation the instructions of a method are titled with when its metadata names none.
const DEFAULT_INSTRUCTIONS_TITLE: &str = "admin::app.configuration.index.sales.payment-methods.instructions";

/// `uniqid($prefix)`: the prefix, then the current time's seconds and microseconds in hex.
pub(crate) fn uniqid(prefix: &str) -> String {
    let now = laravel::now().timestamp();

    format!("{prefix}{:08x}{:05x}", now.as_second(), now.subsec_microsecond())
}

/// A method code that names one key of `payment_methods` and of `sales.payment_methods`.
fn is_valid_code(code: &str) -> bool {
    !code.is_empty() && !code.contains('.')
}

/// What the package of the method declares under `config('payment_methods.<code>')`, when it
/// declares anything.
pub fn metadata(code: &str) -> Option<&'static Map<String, Value>> {
    if !is_valid_code(code) {
        return None;
    }

    config::get(&format!("payment_methods.{code}"))?.as_object()
}

/// Whether the method is paid outside the store and may take the admin's manual orders: a
/// package registered it in [`gateways`] and declares it `offline: true` in its metadata.
pub fn is_offline(code: &str) -> bool {
    gateways::find(code).is_some()
        && metadata(code).is_some_and(|metadata| metadata.get("offline") == Some(&Value::Bool(true)))
}

/// Whether the cart may pay with the method now: a package registered it and it is available
/// for the cart.
pub async fn is_available(cart: &Cart, code: &str) -> laravel::Result<bool> {
    match gateways::find(code) {
        Some(gateway) => gateway.is_available(cart).await,
        None => Ok(false),
    }
}

/// Whether the admin may place the cart's order with the method: it is [offline](is_offline) and
/// [available](is_available) for the cart.
pub async fn is_offline_available(cart: &Cart, code: &str) -> laravel::Result<bool> {
    Ok(is_offline(code) && is_available(cart, code).await?)
}

/// The methods the cart may pay with now, as checkout lists them (the shape of
/// `Payment::getPaymentMethods()`), by their sort order.
pub async fn available_methods(cart: &Cart) -> laravel::Result<Vec<Value>> {
    list(cart, false).await
}

/// The [offline](is_offline) methods the cart may pay with now: what the admin's order screen
/// offers.
pub async fn available_offline_methods(cart: &Cart) -> laravel::Result<Vec<Value>> {
    list(cart, true).await
}

/// Every registered [offline](is_offline) method, available or not, as the listings name them:
/// the methods an admin may record a manual payment with.
pub async fn offline_methods() -> laravel::Result<Vec<Value>> {
    let mut methods = Vec::new();

    for gateway in gateways::all() {
        if is_offline(gateway.code()) {
            methods.push(entry(gateway.code(), gateway.listing().await?));
        }
    }

    sort(&mut methods);

    Ok(methods)
}

async fn list(cart: &Cart, offline_only: bool) -> laravel::Result<Vec<Value>> {
    let mut methods = Vec::new();

    for gateway in gateways::all() {
        if offline_only && !is_offline(gateway.code()) {
            continue;
        }

        if !gateway.is_available(cart).await? {
            continue;
        }

        methods.push(entry(gateway.code(), gateway.listing().await?));
    }

    sort(&mut methods);

    Ok(methods)
}

fn entry(code: &str, listing: gateways::Listing) -> Value {
    json!({
        "method": code,
        "method_title": listing.title,
        "description": listing.description,
        "sort": listing.sort,
        "image": listing.image,
    })
}

/// By `sort`, keeping the registration order between equal ones.
fn sort(methods: &mut [Value]) {
    methods.sort_by(|a, b| {
        let sort = |method: &Value| to_number(&method["sort"]).unwrap_or_default();

        sort(a).partial_cmp(&sort(b)).unwrap_or(Ordering::Equal)
    });
}

/// The title a payment of the method is saved with: the title checkout lists the method under,
/// else its configured `sales.payment_methods.<code>.title`. `None` when no package registers
/// the method.
pub async fn title(code: &str) -> laravel::Result<Option<String>> {
    let Some(gateway) = gateways::find(code) else {
        return Ok(None);
    };

    let listed = gateway.listing().await?.title;
    if !listed.is_empty() {
        return Ok(Some(listed));
    }

    let configured = config::display(
        &core::load()
            .await?
            .config_data(&format!("sales.payment_methods.{code}.title")),
    );

    Ok(Some(configured).filter(|title| !title.is_empty()))
}

/// The title a stored payment is shown with: the method's configured title while it has one,
/// else the title the payment was saved with, else its code. An order paid with a method whose
/// package is since disabled or removed keeps its name.
pub fn display_title(core: &core::Core, code: &str, stored: Option<&str>) -> String {
    let configured = if is_valid_code(code) {
        config::display(&core.config_data(&format!("sales.payment_methods.{code}.title")))
    } else {
        String::new()
    };

    if !configured.is_empty() {
        return configured;
    }

    match stored.filter(|stored| !stored.is_empty()) {
        Some(stored) => stored.to_owned(),
        None => code.to_owned(),
    }
}

/// Port of `Payment::getAdditionalDetails($code)`: the instructions the method's metadata points
/// at (`instructions_field`), titled with its `instructions_title`; an empty list when it has
/// none.
pub async fn additional_details(code: &str) -> laravel::Result<Value> {
    Ok(additional_details_in(&*core::load().await?, code))
}

/// [`additional_details`] read from a loaded core, for the views.
pub fn additional_details_in(core: &core::Core, code: &str) -> Value {
    let Some(metadata) = metadata(code) else {
        return json!([]);
    };

    let Some(field) = metadata
        .get("instructions_field")
        .and_then(Value::as_str)
        .filter(|field| is_valid_code(field))
    else {
        return json!([]);
    };

    let value = core.config_data(&format!("sales.payment_methods.{code}.{field}"));

    if is_empty(&value) {
        return json!([]);
    }

    let title = metadata
        .get("instructions_title")
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty())
        .unwrap_or(DEFAULT_INSTRUCTIONS_TITLE);

    json!({
        "title": trans(title, &[]),
        "value": value,
    })
}
