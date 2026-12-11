//! Port of `packages/Webkul/Stripe/src/Payment/Stripe.php`: Stripe Checkout, talking to the
//! Stripe API (`https://api.stripe.com/v1`) through the HTTP client.

use laravel::http::client;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    config_data, config_or_trans, config_string, currency_decimal, hmac_sha256_hex, image_or_asset, is_active, route,
};
use crate::checkout::{float, float_or_zero};
use crate::models::checkout::{Cart, CartItem};
use crate::models::product::Product;
use crate::product::data::is_empty;
use crate::support::core;
use crate::support::php;
use crate::support::translator::trans;

/// The Stripe API the PHP SDK talks to.
const API_URL: &str = "https://api.stripe.com/v1";

/// `Webhook::DEFAULT_TOLERANCE`: how old, in seconds, a signed webhook may be.
const WEBHOOK_TOLERANCE: i64 = 300;

/// Port of `Webkul\Stripe\Payment\Stripe`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stripe;

/// A Checkout Session as the Stripe API returns it (`Stripe\Checkout\Session`).
#[derive(Clone, Debug, Deserialize)]
pub struct CheckoutSession {
    pub id: String,
    pub url: Option<String>,
    pub payment_status: Option<String>,
    pub payment_intent: Option<String>,
    #[serde(default)]
    pub metadata: Value,
}

/// A webhook event Stripe signed (`Stripe\Event`).
#[derive(Clone, Debug, Deserialize)]
pub struct Event {
    pub id: String,
    pub r#type: String,
    pub data: EventData,
}

/// `$event->data`.
#[derive(Clone, Debug, Deserialize)]
pub struct EventData {
    pub object: Value,
}

/// Port of `Stripe\Exception\UnknownApiErrorException`: Stripe answered with an error of no more
/// specific kind, such as its `api_error` when it is unavailable.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct UnknownApiError {
    pub status: u16,
    pub message: String,
}

impl Stripe {
    /// `$code`.
    pub const CODE: &str = "stripe";

    /// `getCode()`.
    pub fn code(&self) -> &'static str {
        Self::CODE
    }

    /// `getTitle()`: the configured title, else `stripe::app.title`.
    pub async fn title(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "title", "stripe::app.title").await
    }

    /// `getDescription()`: the configured description, else `stripe::app.description`.
    pub async fn description(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "description", "stripe::app.description").await
    }

    /// `getImage()`: the configured image's storage URL, else the bundled Stripe logo.
    pub async fn image(&self) -> laravel::Result<String> {
        image_or_asset(Self::CODE, "images/stripe.png").await
    }

    /// `getRedirectUrl()`: `route('stripe.standard.redirect')`.
    pub fn redirect_url(&self) -> laravel::Result<String> {
        route("stripe.standard.redirect")
    }

    /// `isAvailable()`: active, and holding the credentials of its mode.
    pub async fn is_available(&self) -> laravel::Result<bool> {
        Ok(is_active(Self::CODE).await? && self.has_valid_credentials().await?)
    }

    /// `getApiKey()`: the secret key of the configured mode.
    pub async fn api_key(&self) -> laravel::Result<Option<String>> {
        self.of_mode("api_test_key", "api_key").await
    }

    /// `getPublishableKey()`: the publishable key of the configured mode.
    pub async fn publishable_key(&self) -> laravel::Result<Option<String>> {
        self.of_mode("api_test_publishable_key", "api_publishable_key").await
    }

    /// `hasValidCredentials()`: both keys of the configured mode are set.
    pub async fn has_valid_credentials(&self) -> laravel::Result<bool> {
        let (key, publishable_key) = if self.is_sandbox().await? {
            ("api_test_key", "api_test_publishable_key")
        } else {
            ("api_key", "api_publishable_key")
        };

        Ok(!is_empty(&config_data(Self::CODE, key).await?)
            && !is_empty(&config_data(Self::CODE, publishable_key).await?))
    }

    /// `createCheckoutSession($cart)`: a Checkout Session charging the cart's lines, shipping and
    /// tax in whole minor units of the base currency, less a single-use coupon for its discount,
    /// noting the cart and its base grand total in the metadata.
    pub async fn create_checkout_session(&self, cart: &Cart) -> laravel::Result<CheckoutSession> {
        let core = core::load().await?;
        let decimals = base_currency_decimals(&core);

        let mut parameters = json!({
            "payment_method_types": ["card"],
            "line_items": self.line_items(cart, &core, decimals).await?,
            "mode": "payment",
            "success_url": format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route("stripe.payment.success")?),
            "cancel_url": format!("{}?session_id={{CHECKOUT_SESSION_ID}}", route("stripe.payment.cancel")?),
            "metadata": {
                "cart_id": cart.id,
                "base_grand_total": cart.base_grand_total.as_ref().map(ToString::to_string).unwrap_or_default(),
            },
        });

        if let Some(coupon) = self.discount_coupon(cart, &core, decimals).await? {
            parameters["discounts"] = json!([{ "coupon": coupon["id"] }]);
        }

        let session = self.request("POST", "/checkout/sessions", &parameters).await?;

        Ok(serde_json::from_value(session)?)
    }

    /// `retrieveCheckoutSession($sessionId)`: the session once it is paid, `None` (PHP `false`)
    /// when it is unpaid or cannot be retrieved.
    pub async fn retrieve_checkout_session(&self, session_id: &str) -> laravel::Result<Option<CheckoutSession>> {
        let session = match self
            .request("GET", &format!("/checkout/sessions/{session_id}"), &json!({}))
            .await
            .and_then(|session| Ok(serde_json::from_value::<CheckoutSession>(session)?))
        {
            Ok(session) => session,
            Err(_) => return Ok(None),
        };

        Ok((session.payment_status.as_deref() == Some("paid")).then_some(session))
    }

    /// `findCheckoutSession($paymentIntentId)`: the session the payment intent was taken through,
    /// `None` when no checkout took it.
    pub async fn find_checkout_session(&self, payment_intent_id: &str) -> laravel::Result<Option<CheckoutSession>> {
        let sessions = self
            .request(
                "GET",
                "/checkout/sessions",
                &json!({ "payment_intent": payment_intent_id, "limit": 1 }),
            )
            .await?;

        match sessions["data"].as_array().and_then(|data| data.first()) {
            Some(session) => Ok(Some(serde_json::from_value(session.clone())?)),
            None => Ok(None),
        }
    }

    /// `getWebhookSecret()`: the webhook signing secret of the configured mode.
    pub async fn webhook_secret(&self) -> laravel::Result<Option<String>> {
        self.of_mode("webhook_test_secret", "webhook_secret").await
    }

    /// `constructWebhookEvent($payload, $signature)`: the event, `None` when no secret is set or
    /// Stripe did not sign the payload with it (within the signature tolerance).
    pub async fn construct_webhook_event(
        &self,
        payload: &str,
        signature: Option<&str>,
    ) -> laravel::Result<Option<Event>> {
        let secret = self.webhook_secret().await?.unwrap_or_default();

        let Some(signature) = signature.filter(|signature| !signature.is_empty() && *signature != "0") else {
            return Ok(None);
        };

        if secret.is_empty() || secret == "0" {
            return Ok(None);
        }

        if !verify_webhook_header(payload, signature, &secret) {
            return Ok(None);
        }

        Ok(serde_json::from_str(payload).ok())
    }

    /// `fromStripeAmount($amount, $currencyCode)`: an amount in the currency's smallest unit back
    /// in the currency, two decimals for a currency the store does not know.
    pub async fn from_stripe_amount(&self, amount: i64, currency_code: &str) -> laravel::Result<f64> {
        let decimals = currency_decimal(currency_code).await?.unwrap_or(2);

        Ok(amount as f64 / 10f64.powi(decimals as i32))
    }

    /// `getConfigData('sandbox') ? $test : $live`.
    async fn of_mode(&self, test: &str, live: &str) -> laravel::Result<Option<String>> {
        let field = if self.is_sandbox().await? { test } else { live };

        config_string(Self::CODE, field).await
    }

    async fn is_sandbox(&self) -> laravel::Result<bool> {
        Ok(!is_empty(&config_data(Self::CODE, "sandbox").await?))
    }

    /// `prepareLineItems($cart)`: a line per item (a whole minor unit price for its quantity, else
    /// its total once), then the shipping and the tax.
    async fn line_items(&self, cart: &Cart, core: &core::Core, decimals: u32) -> laravel::Result<Vec<Value>> {
        let currency = core.base_currency_code().to_lowercase();
        let mut line_items = Vec::new();

        let items = match cart.items.try_loaded() {
            Some(items) => items.to_vec(),
            None => cart.items().get().await?,
        };

        for item in &items {
            let base_price = float(&item.base_price);
            let whole_unit_price = is_whole_minor_unit(base_price, decimals);

            line_items.push(json!({
                "price_data": {
                    "currency": currency,
                    "product_data": { "name": product_name(item).await? },
                    "unit_amount_decimal": format_decimal_amount(
                        if whole_unit_price { base_price } else { float(&item.base_total) },
                        decimals,
                    ),
                },
                "quantity": if whole_unit_price { item.quantity } else { 1 },
            }));
        }

        let base_shipping_amount = float(&cart.base_shipping_amount);

        if base_shipping_amount > 0.0 {
            line_items.push(json!({
                "price_data": {
                    "currency": currency,
                    "product_data": { "name": trans("stripe::app.line-items.shipping", &[]) },
                    "unit_amount_decimal": format_decimal_amount(base_shipping_amount, decimals),
                },
                "quantity": 1,
            }));
        }

        let base_tax_total = float_or_zero(cart.base_tax_total.as_ref());

        if base_tax_total > 0.0 {
            line_items.push(json!({
                "price_data": {
                    "currency": currency,
                    "product_data": { "name": trans("stripe::app.line-items.tax", &[]) },
                    "unit_amount_decimal": format_decimal_amount(base_tax_total, decimals),
                },
                "quantity": 1,
            }));
        }

        Ok(line_items)
    }

    /// `prepareDiscount($cart)`: a single-use coupon taking the cart's discount off, `None` when
    /// the cart carries none.
    async fn discount_coupon(&self, cart: &Cart, core: &core::Core, decimals: u32) -> laravel::Result<Option<Value>> {
        let amount = php::round(
            minor_units(float_or_zero(cart.base_discount_amount.as_ref()), decimals),
            0,
        ) as i64;

        if amount <= 0 {
            return Ok(None);
        }

        let coupon = self
            .request(
                "POST",
                "/coupons",
                &json!({
                    "name": trans("stripe::app.line-items.discount", &[]),
                    "amount_off": amount,
                    "currency": core.base_currency_code().to_lowercase(),
                    "duration": "once",
                    "max_redemptions": 1,
                }),
            )
            .await?;

        Ok(Some(coupon))
    }

    /// A request to the Stripe API with the secret key, its parameters form encoded as the PHP
    /// SDK sends them; an error response fails with [`UnknownApiError`].
    async fn request(&self, method: &str, path: &str, parameters: &Value) -> laravel::Result<Value> {
        let api_key = self.api_key().await?.unwrap_or_default();
        let encoded = php::http_build_query(parameters.as_object().unwrap_or(&Map::new()));
        let url = format!("{API_URL}{path}");

        let request = if method == "GET" {
            let url = if encoded.is_empty() {
                url
            } else {
                format!("{url}?{encoded}")
            };

            client::get(url)
        } else {
            client::post(url).body(encoded, "application/x-www-form-urlencoded")
        };

        let response = request.token(api_key).await?;
        let body: Value = response.json().unwrap_or(Value::Null);

        if !response.successful() {
            return Err(UnknownApiError {
                status: response.status().as_u16(),
                message: body["error"]["message"].as_str().unwrap_or_default().to_owned(),
            }
            .into());
        }

        Ok(body)
    }
}

/// `core()->getBaseCurrency()->decimal ?? 2`.
fn base_currency_decimals(core: &core::Core) -> u32 {
    core.base_currency().map_or(2, |currency| currency.decimal)
}

/// `minorUnits($amount)`.
fn minor_units(amount: f64, decimals: u32) -> f64 {
    amount * 10f64.powi(decimals as i32)
}

/// `formatDecimalAmount($amount)`: `sprintf('%.4F', round(minorUnits($amount)))`.
fn format_decimal_amount(amount: f64, decimals: u32) -> String {
    format!("{:.4}", php::round(minor_units(amount, decimals), 0))
}

/// `isWholeMinorUnit($amount)`.
fn is_whole_minor_unit(amount: f64, decimals: u32) -> bool {
    let minor_units = minor_units(amount, decimals);

    (minor_units - php::round(minor_units, 0)).abs() < 0.00001
}

/// `$item->product->name`.
async fn product_name(item: &CartItem) -> laravel::Result<Value> {
    match Product::find(item.product_id).await? {
        Some(product) => product.attribute_value("name").await,
        None => Ok(Value::Null),
    }
}

/// `Stripe\WebhookSignature::verifyHeader`: one of the header's `v1` signatures is the payload's
/// HMAC-SHA256 at its timestamp `t`, and that timestamp is within the tolerance.
fn verify_webhook_header(payload: &str, header: &str, secret: &str) -> bool {
    let mut timestamp = None;
    let mut signatures = Vec::new();

    for part in header.split(',') {
        match part.split_once('=') {
            Some(("t", value)) => timestamp = value.trim().parse::<i64>().ok(),
            Some(("v1", value)) => signatures.push(value.trim()),
            _ => {}
        }
    }

    let Some(timestamp) = timestamp else {
        return false;
    };

    if signatures.is_empty() {
        return false;
    }

    let expected = hmac_sha256_hex(secret, &format!("{timestamp}.{payload}"));

    if !signatures
        .iter()
        .any(|signature| super::hash_equals(&expected, signature))
    {
        return false;
    }

    (laravel::now().timestamp().as_second() - timestamp).abs() <= WEBHOOK_TOLERANCE
}
