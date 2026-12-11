//! Port of `Laravel\Cashier\Http\Controllers\PaymentController` and its `VerifyRedirectUrl`
//! middleware: the `cashier.payment` route that Bagisto's `laravel/cashier` dependency registers.
//!
//! Bagisto never sets Cashier up (its Stripe package calls the Stripe SDK itself): no
//! `STRIPE_SECRET`, and no billable model at Cashier's default `App\Models\User`. So the payment
//! page never renders: without a secret the Stripe client fails, a payment Stripe doesn't know is a
//! `404`, and a payment it knows fails where `Payment::customer()` resolves the missing model.

use laravel::http::client;
use laravel::prelude::*;
use serde_json::Value;

use crate::config::cashier::Cashier;
use crate::support::{php, routes};

/// `Cashier::$apiBaseUrl`.
const API_URL: &str = "https://api.stripe.com/v1";

/// `Cashier::STRIPE_VERSION`, the API version the client pins.
const STRIPE_VERSION: &str = "2025-08-27.basil";

/// `cashier.payment`: the form gathering the extra verification a payment needs.
pub async fn show(Params(id): Params<String>, request: Request) -> laravel::Result<Response> {
    verify_redirect_url(&request)?;

    retrieve_payment_intent(&id).await?;

    // `new Payment(..)`, `$payment->amount()` and the view data before `$payment->customer()`
    // only read the payment intent; `Cashier::findBillable()` then reads the traits of the
    // missing `App\Models\User`, which Laravel turns into an `ErrorException`.
    Err(laravel::Error::msg(
        "class_parents(): Class App\\Models\\User does not exist and could not be loaded",
    ))
}

/// `VerifyRedirectUrl::handle`: a `redirect` to another host is refused.
fn verify_redirect_url(request: &Request) -> laravel::Result<()> {
    let full_url = request.full_url();
    let query = full_url.split_once('?').map(|(_, query)| query).unwrap_or_default();
    let redirect = routes::parse_query(query)
        .get("redirect")
        .cloned()
        .unwrap_or(Value::Null);

    let redirect = match redirect {
        Value::String(redirect) if !redirect.is_empty() && redirect != "0" => redirect,
        Value::String(_) | Value::Null => return Ok(()),
        _ => {
            return Err(laravel::Error::msg(
                "parse_url(): Argument #1 ($url) must be of type string, array given",
            ));
        }
    };

    if let Some(host) = url_host(&redirect)
        && !host.eq_ignore_ascii_case(&request.host())
    {
        return Err(laravel::abort_with(403, "Redirect host mismatch."));
    }

    Ok(())
}

/// `parse_url($url)['host']`.
fn url_host(url: &str) -> Option<&str> {
    let after_scheme = match url.split_once(':') {
        Some((scheme, rest))
            if !scheme.is_empty()
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) =>
        {
            rest
        }
        _ => url,
    };

    let authority = after_scheme.strip_prefix("//")?;
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = match host.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => host,
    };

    (!host.is_empty()).then_some(host)
}

/// `Cashier::stripe()->paymentIntents->retrieve($id, ['expand' => ['payment_method']])`, a
/// request the Stripe API refuses as invalid (`InvalidRequestException`) being a `404`.
async fn retrieve_payment_intent(id: &str) -> laravel::Result<Value> {
    let api_key = laravel::config().section::<Cashier>().secret.clone();

    let api_key = match api_key {
        None => {
            return Err(laravel::Error::msg(
                "No API key provided. Set your API key when constructing the StripeClient instance, or provide it on a per-request basis using the `api_key` key in the $opts argument.",
            ));
        }
        Some(key) if key.is_empty() => return Err(laravel::Error::msg("api_key cannot be the empty string")),
        Some(key) if key.chars().any(char::is_whitespace) => {
            return Err(laravel::Error::msg("api_key cannot contain whitespace"));
        }
        Some(key) => key,
    };

    let url = format!(
        "{API_URL}/payment_intents/{}?{}",
        php::rawurlencode(id),
        "expand%5B0%5D=payment_method"
    );

    let response = client::get(url)
        .header("Stripe-Version", STRIPE_VERSION)
        .token(api_key)
        .await?;
    let body: Value = response.json().unwrap_or(Value::Null);

    if response.successful() {
        return Ok(body);
    }

    let error = &body["error"];
    let invalid_request = match response.status().as_u16() {
        400 => error["code"] != "rate_limit" && error["type"] != "idempotency_error",
        404 => true,
        _ => false,
    };

    if invalid_request {
        return Err(laravel::abort_with(404, "Payment not found."));
    }

    Err(laravel::Error::msg(
        error["message"].as_str().unwrap_or_default().to_owned(),
    ))
}
