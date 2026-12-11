//! Port of `packages/Webkul/Razorpay/src/Payment/RazorpayPayment.php`: Razorpay's checkout,
//! talking to the Razorpay API (`https://api.razorpay.com/v1`) through the HTTP client.

use laravel::http::client;
use serde_json::{Value, json};

use super::{
    config_flag, config_or_trans, config_string, hash_equals, hmac_sha256_hex, image_or_asset, is_active, route,
};
use crate::models::checkout::{Cart, CartAddress};
use crate::product::data::is_empty;
use crate::support::core;
use crate::support::translator::trans;

/// The Razorpay API the PHP SDK (`Razorpay\Api\Api`) talks to.
const API_URL: &str = "https://api.razorpay.com/v1";

/// Port of `Webkul\Razorpay\Payment\RazorpayPayment`.
#[derive(Clone, Copy, Debug, Default)]
pub struct RazorpayPayment;

impl RazorpayPayment {
    /// `$code`.
    pub const CODE: &str = "razorpay";

    /// `RECEIPT_PREFIX`.
    pub const RECEIPT_PREFIX: &str = "receipt_";

    /// `$supportedCurrencies`.
    const SUPPORTED_CURRENCIES: [&str; 1] = ["INR"];

    /// `getCode()`.
    pub fn code(&self) -> &'static str {
        Self::CODE
    }

    /// `getTitle()`: the configured title, else `razorpay::app.title`.
    pub async fn title(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "title", "razorpay::app.title").await
    }

    /// `getDescription()`: the configured description, else `razorpay::app.description`.
    pub async fn description(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "description", "razorpay::app.description").await
    }

    /// `getImage()`: the configured image's storage URL, else the bundled Razorpay logo.
    pub async fn image(&self) -> laravel::Result<String> {
        image_or_asset(Self::CODE, "images/razorpay.png").await
    }

    /// `getRedirectUrl()`: `route('razorpay.payment.redirect')`.
    pub fn redirect_url(&self) -> laravel::Result<String> {
        route("razorpay.payment.redirect")
    }

    /// `isAvailable()`: active, and holding the key and secret of its mode.
    pub async fn is_available(&self) -> laravel::Result<bool> {
        Ok(is_active(Self::CODE).await? && self.has_valid_credentials().await?)
    }

    /// `isSandbox()`.
    pub async fn is_sandbox(&self) -> laravel::Result<bool> {
        config_flag(Self::CODE, "sandbox").await
    }

    /// `getApiKey()`: the client id of the configured mode.
    pub async fn api_key(&self) -> laravel::Result<Option<String>> {
        let field = if self.is_sandbox().await? {
            "test_client_id"
        } else {
            "client_id"
        };

        config_string(Self::CODE, field).await
    }

    /// `getApiSecret()`: the client secret of the configured mode.
    pub async fn api_secret(&self) -> laravel::Result<Option<String>> {
        let field = if self.is_sandbox().await? {
            "test_client_secret"
        } else {
            "client_secret"
        };

        config_string(Self::CODE, field).await
    }

    /// `getMerchantName()`.
    pub async fn merchant_name(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "merchant_name").await
    }

    /// `getMerchantDescription()`.
    pub async fn merchant_description(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "merchant_desc").await
    }

    /// `hasValidCredentials()`: the key and secret of the configured mode are set.
    pub async fn has_valid_credentials(&self) -> laravel::Result<bool> {
        let filled = |value: Option<String>| value.is_some_and(|value| !is_empty(&Value::String(value)));

        Ok(filled(self.api_key().await?) && filled(self.api_secret().await?))
    }

    /// `getSupportedCurrencies()`: the currencies Razorpay settles in.
    pub fn supported_currencies(&self) -> Vec<String> {
        Self::SUPPORTED_CURRENCIES
            .iter()
            .map(|code| (*code).to_owned())
            .collect()
    }

    /// `isCurrencySupported($currency)`.
    pub fn is_currency_supported(&self, currency: &str) -> bool {
        Self::SUPPORTED_CURRENCIES.contains(&currency.to_uppercase().as_str())
    }

    /// `fetchPayment($paymentId)`: the payment's `order_id`, `amount`, `currency` and `status`
    /// (`GET /v1/payments/{id}`), `None` when Razorpay cannot be asked.
    pub async fn fetch_payment(&self, payment_id: &str) -> laravel::Result<Option<Value>> {
        let payment = async {
            let response = client::get(format!("{API_URL}/payments/{payment_id}"))
                .basic_auth(
                    self.api_key().await?.unwrap_or_default(),
                    self.api_secret().await?.unwrap_or_default(),
                )
                .ensure_successful()
                .await?;

            laravel::Result::<Value>::Ok(response.json()?)
        }
        .await;

        let payment = match payment {
            Ok(payment) => payment,
            Err(error) => {
                tracing::error!(%error, "Razorpay payment fetch failed");

                return Ok(None);
            }
        };

        Ok(Some(json!({
            "order_id": payment.get("order_id").cloned().unwrap_or(Value::Null),
            "amount": payment.get("amount").filter(|amount| !amount.is_null()).map(|amount| {
                amount.as_i64().or_else(|| amount.as_f64().map(|amount| amount as i64)).unwrap_or(0)
            }),
            "currency": payment.get("currency").cloned().unwrap_or(Value::Null),
            "status": payment.get("status").cloned().unwrap_or(Value::Null),
        })))
    }

    /// `getAmountInSubunits($cart)`: the cart's base grand total in paise.
    pub fn amount_in_subunits(&self, cart: &Cart) -> i64 {
        crate::support::php::round(
            crate::checkout::float_or_zero(cart.base_grand_total.as_ref()) * 100.0,
            0,
        ) as i64
    }

    /// `createOrder($cart)`: the Razorpay order for the cart's amount (`POST /v1/orders`).
    pub async fn create_order(&self, cart: &Cart) -> laravel::Result<Value> {
        let currency = self.currency_of(cart).await?;

        if !self.is_currency_supported(&currency) {
            return Err(laravel::Error::msg(trans(
                "razorpay::app.response.supported-currency-error",
                &[
                    ("currency", currency.as_str()),
                    ("supportedCurrencies", &Self::SUPPORTED_CURRENCIES.join(", ")),
                ],
            )));
        }

        let response = client::post(format!("{API_URL}/orders"))
            .basic_auth(
                self.api_key().await?.unwrap_or_default(),
                self.api_secret().await?.unwrap_or_default(),
            )
            .json(json!({
                "amount": self.amount_in_subunits(cart),
                "currency": currency,
                "receipt": format!("{}{}", Self::RECEIPT_PREFIX, cart.id),
                "payment_capture": 1,
                "notes": { "cart_id": cart.id },
            }))
            .ensure_successful()
            .await?;

        Ok(response.json()?)
    }

    /// `preparePaymentData($cart, $razorpayOrder)`: what the drop-in UI is opened with.
    pub async fn prepare_payment_data(&self, cart: &Cart, razorpay_order: &Value) -> laravel::Result<Value> {
        let billing_address = CartAddress::query()
            .filter(CartAddress::cart_id.eq(cart.id))
            .filter(CartAddress::address_type.eq(CartAddress::ADDRESS_TYPE_BILLING))
            .first()
            .await?
            .ok_or_else(|| laravel::Error::msg("Attempt to read property \"name\" on null"))?;

        let name = format!("{} {}", billing_address.first_name, billing_address.last_name);

        Ok(json!({
            "key": self.api_key().await?,
            "amount": self.amount_in_subunits(cart),
            "currency": self.currency_of(cart).await?,
            "name": self.merchant_name().await?,
            "description": self.merchant_description().await?,
            "image": self.image().await?,
            "order_id": razorpay_order.get("id").cloned().unwrap_or(Value::Null),
            "theme_color": "#0041FF",
            "prefill": {
                "name": name,
                "email": billing_address.email,
                "contact": billing_address.phone,
            },
        }))
    }

    /// `verifySignature($orderId, $paymentId, $signature)`: whether the signature is the
    /// HMAC-SHA256 of `order_id|payment_id` with the secret.
    pub async fn verify_signature(
        &self,
        order_id: Option<&str>,
        payment_id: Option<&str>,
        signature: Option<&str>,
    ) -> laravel::Result<bool> {
        let present = |value: &Option<&str>| value.is_some_and(|value| !value.is_empty() && value != "0");

        if !(present(&order_id) && present(&payment_id) && present(&signature)) {
            return Ok(false);
        }

        let (Some(order_id), Some(payment_id), Some(signature)) = (order_id, payment_id, signature) else {
            return Ok(false);
        };

        let generated_signature = hmac_sha256_hex(
            &self.api_secret().await?.unwrap_or_default(),
            &format!("{order_id}|{payment_id}"),
        );

        Ok(hash_equals(&generated_signature, signature))
    }

    /// `strtoupper($cart->base_currency_code ?? core()->getBaseCurrencyCode())`.
    async fn currency_of(&self, cart: &Cart) -> laravel::Result<String> {
        let currency = match &cart.base_currency_code {
            Some(code) => code.clone(),
            None => core::load().await?.base_currency_code(),
        };

        Ok(currency.to_uppercase())
    }
}
