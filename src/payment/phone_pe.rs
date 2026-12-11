//! Port of `Webkul\PhonePe\Payment\PhonePe`: PhonePe's Standard Checkout v2 API.

use laravel::cache;
use laravel::http::client;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{config_flag, config_string, route};
use crate::models::checkout::Cart;
use crate::product::data::is_empty;
use crate::support::core::config::display;
use crate::support::{php, routes};

/// `PhonePe::$supportedCurrencies`.
const SUPPORTED_CURRENCIES: [&str; 1] = ["INR"];

/// The PhonePe payment method.
pub struct PhonePe;

impl PhonePe {
    /// `PhonePe::$code`.
    pub const CODE: &'static str = "phonepe";

    /// `getSupportedCurrencies()`.
    pub fn supported_currencies(&self) -> Vec<String> {
        SUPPORTED_CURRENCIES.iter().map(|code| (*code).to_owned()).collect()
    }

    /// `isCurrencySupported($currency)`.
    pub fn is_currency_supported(&self, currency: &str) -> bool {
        SUPPORTED_CURRENCIES.contains(&currency.to_uppercase().as_str())
    }

    /// `getRedirectUrl()`.
    pub fn redirect_url(&self) -> laravel::Result<String> {
        route("phonepe.redirect")
    }

    /// `hasValidCredentials()`: a merchant id, client secret and client id are set.
    pub async fn has_valid_credentials(&self) -> laravel::Result<bool> {
        for field in ["merchant_id", "client_secret", "client_id"] {
            if config_string(Self::CODE, field)
                .await?
                .is_none_or(|value| is_empty(&Value::String(value)))
            {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// `getPaymentUrl()`: PhonePe's sandbox or production API.
    pub async fn payment_url(&self) -> laravel::Result<&'static str> {
        Ok(if config_flag(Self::CODE, "sandbox").await? {
            "https://api-preprod.phonepe.com/apis/pg-sandbox"
        } else {
            "https://api.phonepe.com/apis/pg"
        })
    }

    /// `generateMerchantOrderId($cartId)`.
    pub fn generate_merchant_order_id(&self, cart_id: u32) -> String {
        format!("PHONE_PE_{cart_id}_{}", laravel::str::random(8).to_uppercase())
    }

    /// `getAccessToken()`: the OAuth token, cached for just under an hour.
    pub async fn access_token(&self) -> laravel::Result<String> {
        cache::remember("phonepe_access_token", 3500.seconds(), async || {
            let fields = json!({
                "client_id": config_string(Self::CODE, "client_id").await?,
                "client_secret": config_string(Self::CODE, "client_secret").await?,
                "client_version": 1,
                "grant_type": "client_credentials",
            });

            let response = client::post(format!("{}/v1/oauth/token", self.payment_url().await?))
                .body(
                    php::http_build_query(fields.as_object().expect("the fields are an object")),
                    "application/x-www-form-urlencoded",
                )
                .await?;

            let body: Value = response.json().unwrap_or(Value::Null);

            laravel::Result::<String>::Ok(match &body["access_token"] {
                Value::Null => String::new(),
                token => display(token),
            })
        })
        .await
    }

    /// `initiatePayment($cart)`: the URL PhonePe sends the shopper to, `None` when PhonePe will
    /// not start the payment.
    pub async fn initiate_payment(&self, cart: &Cart) -> laravel::Result<Option<String>> {
        let started = async {
            let payload = self.payment_data(cart)?;

            let response = client::post(format!("{}/checkout/v2/pay", self.payment_url().await?))
                .header("Authorization", format!("O-Bearer {}", self.access_token().await?))
                .json(payload)
                .await?;

            let body: Value = response.json().unwrap_or(Value::Null);

            laravel::Result::<Option<String>>::Ok(match &body["redirectUrl"] {
                Value::Null => None,
                url => Some(display(url)),
            })
        };

        Ok(match started.await {
            Ok(url) => url,
            Err(error) => {
                tracing::error!("PhonePe Payment Initiation Failed: {error}");

                None
            }
        })
    }

    /// `checkPaymentStatus($merchantOrderId)`: PhonePe's status of the order, with the access
    /// token as `data.token`, and the body as PhonePe sent it as `raw`.
    pub async fn check_payment_status(&self, merchant_order_id: &str) -> laravel::Result<Value> {
        let response = client::get(format!(
            "{}/checkout/v2/order/{merchant_order_id}/status",
            self.payment_url().await?
        ))
        .header("Authorization", format!("O-Bearer {}", self.access_token().await?))
        .header("Content-Type", "application/json")
        .await?;

        let raw: Value = response.json().unwrap_or(Value::Null);

        let mut data = match &raw {
            Value::Object(data) => data.clone(),
            _ => serde_json::Map::new(),
        };
        data.insert("token".into(), json!(self.access_token().await?));

        Ok(json!({ "data": data, "raw": raw }))
    }

    /// `getPaymentData($cart)`.
    fn payment_data(&self, cart: &Cart) -> laravel::Result<Value> {
        let merchant_order_id = self.generate_merchant_order_id(cart.id);

        Ok(json!({
            "merchantOrderId": merchant_order_id,
            "amount": amount_in_paise(cart),
            "expireAfter": 1200,
            "paymentFlow": {
                "type": "PG_CHECKOUT",
                "message": "Payment message used for collect requests",
                "merchantUrls": {
                    "redirectUrl": routes::url(
                        "phonepe.callback",
                        vec![routes::Param::Named("merchantOrderId".into(), merchant_order_id.clone())],
                    )?,
                },
            },
            "metaInfo": {
                "udf1": cart.id,
                "udf2": cart.customer_email,
            },
        }))
    }
}

/// `(int) round($cart->base_grand_total * 100)`.
pub fn amount_in_paise(cart: &Cart) -> i64 {
    php::round(
        crate::checkout::float_or_zero(cart.base_grand_total.as_ref()) * 100.0,
        0,
    ) as i64
}
