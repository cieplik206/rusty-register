//! Bagisto's payment gateway packages (`Webkul\Stripe`, `Webkul\PayGlocal`, `Webkul\PayU`,
//! `Webkul\Paypal`, `Webkul\Razorpay`), and what they share of `Webkul\Payment\Payment\Payment`.

pub mod gateways;
pub mod methods;
pub mod pay_glocal;
pub mod pay_u;
pub mod paypal;
pub mod phone_pe;
pub mod razorpay;
pub mod stripe;

use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};
use std::cmp::Ordering;

use crate::models::checkout::Cart;
use crate::models::core::Currency;
use crate::product::data::{is_empty, to_number};
use crate::support::core::{self, config::display};
use crate::support::translator::trans;
use crate::support::{routes, theme};

/// `Payment::getConfigData($field)`: `sales.payment_methods.{code}.{field}`.
async fn config_data(code: &str, field: &str) -> laravel::Result<Value> {
    Ok(core::load()
        .await?
        .config_data(&format!("sales.payment_methods.{code}.{field}")))
}

/// `getConfigData($field)` as a string, `None` when it is not set.
async fn config_string(code: &str, field: &str) -> laravel::Result<Option<String>> {
    Ok(match config_data(code, field).await? {
        Value::Null => None,
        value => Some(display(&value)),
    })
}

/// `(bool) getConfigData($field)`.
async fn config_flag(code: &str, field: &str) -> laravel::Result<bool> {
    Ok(!is_empty(&config_data(code, field).await?))
}

/// `Payment::isAvailable()`: `getConfigData('active')`.
async fn is_active(code: &str) -> laravel::Result<bool> {
    config_flag(code, "active").await
}

/// `getConfigData($field) ?? trans($default)`.
async fn config_or_trans(code: &str, field: &str, default: &str) -> laravel::Result<String> {
    Ok(config_string(code, field).await?.unwrap_or_else(|| trans(default, &[])))
}

/// `$url ? Storage::url($url) : bagisto_asset($default, 'shop')`: the configured image, else the
/// gateway's bundled logo.
async fn image_or_asset(code: &str, default: &str) -> laravel::Result<String> {
    match config_data(code, "image").await? {
        value if !is_empty(&value) => laravel::storage::url(&display(&value)).await,
        _ => theme::asset(default, Some("shop")),
    }
}

/// `route($name)`.
fn route(name: &str) -> laravel::Result<String> {
    routes::url(name, Vec::new())
}

/// `hash('sha512', $message)`.
fn sha512_hex(message: &str) -> String {
    hex::encode(Sha512::digest(message.as_bytes()))
}

/// `hash_hmac('sha256', $message, $key)`.
fn hmac_sha256_hex(key: &str, message: &str) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(message.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// `uniqid($prefix)`: the prefix, then the current time's seconds and microseconds in hex.
pub(crate) fn uniqid(prefix: &str) -> String {
    let now = laravel::now().timestamp();

    format!("{prefix}{:08x}{:05x}", now.as_second(), now.subsec_microsecond())
}

/// `hash_equals($known, $user)`: compares in time independent of where the strings differ.
fn hash_equals(known: &str, user: &str) -> bool {
    if known.len() != user.len() {
        return false;
    }

    known
        .bytes()
        .zip(user.bytes())
        .fold(0u8, |difference, (left, right)| difference | (left ^ right))
        == 0
}

/// `core()->getAllCurrencies()->firstWhere('code', strtoupper($code))?->decimal`. PHP's
/// `getAllCurrencies` reads the table on every call, so this asks the database rather than the
/// `core()` snapshot, which a currency created since it was loaded is missing from.
async fn currency_decimal(code: &str) -> laravel::Result<Option<u32>> {
    Ok(Currency::query()
        .filter(Currency::code.eq(code.to_uppercase()))
        .first()
        .await?
        .map(|currency| currency.decimal))
}

/// Port of `Payment::getSupportedPaymentMethods()['payment_methods']` (`getPaymentMethods`): the
/// available methods of `config('payment_methods')`, by their sort order. `cart` is the one the
/// `Cart` facade holds, which cash on delivery reads.
pub async fn supported_payment_methods(cart: Option<&Cart>) -> laravel::Result<Vec<Value>> {
    let codes: Vec<String> = match core::config::get("payment_methods") {
        Some(Value::Object(methods)) => methods.keys().cloned().collect(),
        _ => Vec::new(),
    };

    let mut payment_methods = Vec::new();

    for code in &codes {
        if !is_available(code, cart).await? {
            continue;
        }

        payment_methods.push(json!({
            "method": code,
            "method_title": title(code).await?,
            "description": description(code).await?,
            "sort": config_data(code, "sort").await?,
            "image": image(code).await?,
        }));
    }

    payment_methods.sort_by(|a, b| {
        let sort = |method: &Value| to_number(&method["sort"]).unwrap_or_default();

        sort(a).partial_cmp(&sort(b)).unwrap_or(Ordering::Equal)
    });

    Ok(payment_methods)
}

/// Port of `Payment::getAdditionalDetails($code)`: the method's instructions, or for money
/// transfer its mailing address, titled; an empty list when it has none.
pub async fn additional_details(code: &str) -> laravel::Result<Value> {
    Ok(additional_details_in(&*core::load().await?, code))
}

/// [`additional_details`] read from a loaded core, for the views.
pub fn additional_details_in(core: &core::Core, code: &str) -> Value {
    let (field, title) = match code {
        "moneytransfer" => (
            "mailing_address",
            "admin::app.configuration.index.sales.payment-methods.mailing-address",
        ),
        _ => (
            "instructions",
            "admin::app.configuration.index.sales.payment-methods.instructions",
        ),
    };

    let value = core.config_data(&format!("sales.payment_methods.{code}.{field}"));

    if crate::product::data::is_empty(&value) {
        return json!([]);
    }

    json!({
        "title": crate::support::translator::trans(title, &[]),
        "value": value,
    })
}

/// `isAvailable()` of the payment method.
async fn is_available(code: &str, cart: Option<&Cart>) -> laravel::Result<bool> {
    match code {
        stripe::Stripe::CODE => stripe::Stripe.is_available().await,
        razorpay::RazorpayPayment::CODE => razorpay::RazorpayPayment.is_available().await,
        pay_u::PayU::CODE => pay_u::PayU.is_available().await,
        pay_glocal::PayGlocal::CODE => pay_glocal::PayGlocal.is_available().await,
        "phonepe" => Ok(is_active(code).await?
            && config_flag(code, "merchant_id").await?
            && config_flag(code, "client_secret").await?
            && config_flag(code, "client_id").await?),
        "cashondelivery" => Ok(is_active(code).await?
            && match cart {
                Some(cart) => cart.has_only_stockable_items().await?,
                None => false,
            }),
        _ => is_active(code).await,
    }
}

/// `getTitle()` of the payment method.
async fn title(code: &str) -> laravel::Result<Value> {
    Ok(match code {
        stripe::Stripe::CODE => Value::String(stripe::Stripe.title().await?),
        razorpay::RazorpayPayment::CODE => Value::String(razorpay::RazorpayPayment.title().await?),
        pay_u::PayU::CODE => Value::String(pay_u::PayU.title().await?),
        pay_glocal::PayGlocal::CODE => Value::String(pay_glocal::PayGlocal.title().await?),
        _ => config_data(code, "title").await?,
    })
}

/// `getDescription()` of the payment method.
async fn description(code: &str) -> laravel::Result<Value> {
    Ok(match code {
        stripe::Stripe::CODE => Value::String(stripe::Stripe.description().await?),
        razorpay::RazorpayPayment::CODE => Value::String(razorpay::RazorpayPayment.description().await?),
        pay_u::PayU::CODE => Value::String(pay_u::PayU.description().await?),
        pay_glocal::PayGlocal::CODE => Value::String(pay_glocal::PayGlocal.description().await?),
        _ => config_data(code, "description").await?,
    })
}

/// `getImage()` of the payment method.
async fn image(code: &str) -> laravel::Result<Value> {
    Ok(Value::String(match code {
        stripe::Stripe::CODE => stripe::Stripe.image().await?,
        razorpay::RazorpayPayment::CODE => razorpay::RazorpayPayment.image().await?,
        pay_u::PayU::CODE => pay_u::PayU.image().await?,
        pay_glocal::PayGlocal::CODE => pay_glocal::PayGlocal.image().await?,
        "phonepe" => image_or_asset(code, "images/phonepe.png").await?,
        "paypal_smart_button" | "paypal_standard" => image_or_asset(code, "images/paypal.png").await?,
        "cashondelivery" => image_or_asset(code, "images/cash-on-delivery.png").await?,
        "moneytransfer" => image_or_asset(code, "images/money-transfer.png").await?,
        _ => return config_data(code, "image").await,
    }))
}
