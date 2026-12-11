//! Port of `packages/Webkul/Paypal`: PayPal Standard (a redirect settled by IPN) and the PayPal
//! Smart Button (the Orders v2 REST API).

use laravel::http::client;
use serde_json::{Map, Value, json};

use super::{config_data, config_flag, config_string, is_active};
use crate::models::checkout::Cart;
use crate::support::core::{self, config::display};
use crate::support::php;

/// `Paypal::getPaypalUrl($params)`: PayPal's web checkout, in the sandbox when configured so.
pub async fn paypal_url(code: &str, params: &Map<String, Value>) -> laravel::Result<String> {
    Ok(format!(
        "https://www.{}paypal.com/cgi-bin/webscr{}",
        if config_flag(code, "sandbox").await? {
            "sandbox."
        } else {
            ""
        },
        if params.is_empty() {
            String::new()
        } else {
            format!("?{}", php::http_build_query(params))
        }
    ))
}

/// `Paypal::formatCurrencyValue($number)`: the amount rounded to the current currency's decimals.
pub fn format_currency_value(number: f64) -> f64 {
    let decimal = core::current()
        .current_currency()
        .map_or(2, |currency| currency.decimal);

    php::round(number, decimal as i32)
}

/// `Paypal::formatPhone($phone)`: the phone number's digits.
pub fn format_phone(phone: &str) -> String {
    phone.chars().filter(char::is_ascii_digit).collect()
}

/// Port of `Webkul\Paypal\Payment\Standard`.
pub mod standard {
    use super::*;
    use crate::checkout::cart::buy_now_token;
    use crate::support::routes::{self, Param};

    /// `StandardController::INTENT_KEY`: the session key holding the cart a PayPal Standard
    /// payment was started for.
    pub const INTENT_KEY: &str = "paypal_standard_intent";

    /// `Standard::$code`.
    pub const CODE: &str = "paypal_standard";

    /// `getIPNUrl()`: where an IPN is posted back to be verified.
    pub async fn ipn_url() -> laravel::Result<&'static str> {
        Ok(if config_flag(CODE, "sandbox").await? {
            "https://ipnpb.sandbox.paypal.com/cgi-bin/webscr"
        } else {
            "https://ipnpb.paypal.com/cgi-bin/webscr"
        })
    }

    /// `getConfigData('business_account')`.
    pub async fn business_account() -> laravel::Result<Option<String>> {
        config_string(CODE, "business_account").await
    }

    /// `getFormFields()`: the fields the redirect page posts to PayPal for the cart, its lines
    /// listed one by one with the shipping as the last of them.
    pub async fn form_fields(cart: &Cart) -> laravel::Result<Map<String, Value>> {
        let core = core::load().await?;
        let selected_shipping_rate = cart.selected_shipping_rate().await?;

        let mut return_params = Vec::new();
        if cart.is_buy_now == Some(true) {
            return_params.push(Param::Named("buy_now".into(), buy_now_token(cart.id)?));
        }

        let mut fields = Map::new();
        fields.insert("business".into(), config_data(CODE, "business_account").await?);
        fields.insert("invoice".into(), json!(cart.id));
        fields.insert("currency_code".into(), json!(cart.cart_currency_code));
        fields.insert("paymentaction".into(), json!("sale"));
        fields.insert(
            "return".into(),
            json!(routes::url("paypal.standard.success", return_params)?),
        );
        fields.insert(
            "cancel_return".into(),
            json!(routes::url("paypal.standard.cancel", Vec::new())?),
        );
        fields.insert(
            "notify_url".into(),
            json!(routes::url("paypal.standard.ipn", Vec::new())?),
        );
        fields.insert("charset".into(), json!("utf-8"));
        fields.insert(
            "item_name".into(),
            json!(core.current_channel().map(|channel| core.channel_name(channel))),
        );
        fields.insert("amount".into(), decimal(cart.sub_total.as_ref()));
        fields.insert("tax".into(), decimal(cart.tax_total.as_ref()));
        fields.insert(
            "shipping".into(),
            selected_shipping_rate
                .as_ref()
                .map_or(json!(0), |rate| json!(rate.price.map(|price| price.to_string()))),
        );
        fields.insert("discount_amount".into(), decimal(cart.discount_amount.as_ref()));

        // `getIsLineItemsEnabled()` is always true.
        fields.insert("cmd".into(), json!("_cart"));
        fields.insert("upload".into(), json!(1));

        let items = cart.items().get().await?;
        for (index, item) in (1..).zip(&items) {
            fields.insert(format!("item_number_{index}"), json!(item.id));
            fields.insert(format!("item_name_{index}"), json!(item.name));
            fields.insert(format!("quantity_{index}"), json!(item.quantity));
            fields.insert(format!("amount_{index}"), json!(item.price.to_string()));
        }

        if let Some(rate) = &selected_shipping_rate {
            let index = items.len() + 1;
            fields.insert(format!("item_number_{index}"), json!(rate.carrier_title));
            fields.insert(format!("item_name_{index}"), json!(rate.method_title));
            fields.insert(format!("quantity_{index}"), json!(1));
            fields.insert(
                format!("amount_{index}"),
                json!(rate.price.map(|price| price.to_string())),
            );
        }

        // `isset()` is false for a null.
        if !fields["tax"].is_null() {
            fields.insert("tax_cart".into(), fields["tax"].clone());
        }
        if !fields["discount_amount"].is_null() {
            fields.insert("discount_amount_cart".into(), fields["discount_amount"].clone());
        }

        let billing_address = cart
            .billing_address()
            .first()
            .await?
            .ok_or_else(|| laravel::Error::msg("Attempt to read property \"city\" on null"))?;

        fields.insert("city".into(), json!(billing_address.city));
        fields.insert("country".into(), json!(billing_address.country));
        fields.insert("email".into(), json!(billing_address.email));
        fields.insert("first_name".into(), json!(billing_address.first_name));
        fields.insert("last_name".into(), json!(billing_address.last_name));
        fields.insert("zip".into(), json!(billing_address.postcode));
        fields.insert("state".into(), json!(billing_address.state));
        fields.insert("address1".into(), json!(billing_address.address));
        fields.insert("address_override".into(), json!(1));

        Ok(fields)
    }

    fn decimal(value: Option<&laravel::numeric::Decimal>) -> Value {
        value.map_or(Value::Null, |value| Value::String(value.to_string()))
    }
}

/// Port of `Webkul\Paypal\Payment\SmartButton`: PayPal's Orders v2 REST API, called the way the
/// PayPal Server SDK calls it.
pub mod smart_button {
    use super::*;

    /// `SmartButton::$code`.
    pub const CODE: &str = "paypal_smart_button";

    /// `SmartButton::$paypalPartnerAttributionId`.
    const PARTNER_ATTRIBUTION_ID: &str = "Bagisto_Cart";

    /// What the SDK throws for a call PayPal refused: the status and the body it answered with.
    #[derive(Debug, thiserror::Error)]
    #[error("{body}")]
    pub struct ApiException {
        pub status: u16,
        pub body: String,
    }

    /// What PHP raises as an `ErrorException` when the SDK cannot read what PayPal answered: an
    /// error of the store's own code, not PayPal's.
    #[derive(Debug, thiserror::Error)]
    #[error("{0}")]
    pub struct RuntimeError(pub String);

    /// `isAvailable()`.
    pub async fn is_available() -> laravel::Result<bool> {
        is_active(CODE).await
    }

    /// `createOrder($body)`.
    pub async fn create_order(body: &Value) -> laravel::Result<Value> {
        call("POST", "/v2/checkout/orders", Some(body), true).await
    }

    /// `captureOrder($orderId)`.
    pub async fn capture_order(order_id: &str) -> laravel::Result<Value> {
        call("POST", &format!("/v2/checkout/orders/{order_id}/capture"), None, true).await
    }

    /// `getOrder($orderId)`.
    pub async fn get_order(order_id: &str) -> laravel::Result<Value> {
        call("GET", &format!("/v2/checkout/orders/{order_id}"), None, false).await
    }

    /// The SDK's environment: PayPal's sandbox or live API host.
    async fn base_url() -> laravel::Result<&'static str> {
        Ok(if config_flag(CODE, "sandbox").await? {
            "https://api-m.sandbox.paypal.com"
        } else {
            "https://api-m.paypal.com"
        })
    }

    /// The SDK's client credentials flow: an access token for the configured client.
    async fn access_token() -> laravel::Result<String> {
        let client_id = config_string(CODE, "client_id").await?.unwrap_or_default();
        let client_secret = config_string(CODE, "client_secret").await?.unwrap_or_default();

        let response = client::post(format!("{}/v1/oauth2/token", base_url().await?))
            .basic_auth(client_id, client_secret)
            .body("grant_type=client_credentials", "application/x-www-form-urlencoded")
            .accept_json()
            .await?;

        let body = read(&response)?;

        Ok(display(&body["access_token"]))
    }

    async fn call(method: &str, path: &str, body: Option<&Value>, attributed: bool) -> laravel::Result<Value> {
        let token = access_token().await?;
        let url = format!("{}{path}", base_url().await?);

        let mut request = if method == "GET" {
            client::get(url)
        } else {
            client::post(url)
        };

        request = request.token(token).accept_json();

        if attributed {
            request = request
                .header("PayPal-Partner-Attribution-Id", PARTNER_ATTRIBUTION_ID)
                .header("Prefer", "return=representation");
        }

        if let Some(body) = body {
            request = request.json(body);
        } else if method != "GET" {
            request = request.body("", "application/json");
        }

        read(&request.await?)
    }

    /// PayPal's answer as the SDK reads it: an `ApiException` for a refusal, the decoded body
    /// otherwise.
    fn read(response: &client::Response) -> laravel::Result<Value> {
        if !response.successful() {
            return Err(ApiException {
                status: response.status().as_u16(),
                body: response.text().into_owned(),
            }
            .into());
        }

        serde_json::from_slice::<Value>(response.bytes()).map_err(|_| RuntimeError(response.text().into_owned()).into())
    }
}
