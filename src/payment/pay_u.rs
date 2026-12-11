//! Port of `packages/Webkul/PayU/src/Payment/PayU.php`: PayU's hosted checkout, whose requests
//! and responses carry a SHA-512 hash salted with the merchant salt.

use serde_json::{Value, json};

use super::{
    config_flag, config_or_trans, config_string, hash_equals, image_or_asset, is_active, route, sha512_hex, uniqid,
};
use crate::models::checkout::{Cart, CartAddress};
use crate::product::data::is_empty;
use crate::support::php;

/// Port of `Webkul\PayU\Payment\PayU`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PayU;

impl PayU {
    /// `$code`.
    pub const CODE: &str = "payu";

    /// `$supportedCurrencies`: the amount is sent rounded to two places, right only for a
    /// currency that has two.
    const SUPPORTED_CURRENCIES: [&str; 1] = ["INR"];

    /// `getCode()`.
    pub fn code(&self) -> &'static str {
        Self::CODE
    }

    /// `getTitle()`: the configured title, else `payu::app.title`.
    pub async fn title(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "title", "payu::app.title").await
    }

    /// `getDescription()`: the configured description, else `payu::app.description`.
    pub async fn description(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "description", "payu::app.description").await
    }

    /// `getImage()`: the configured image's storage URL, else the bundled PayU logo.
    pub async fn image(&self) -> laravel::Result<String> {
        image_or_asset(Self::CODE, "images/payu.png").await
    }

    /// `getRedirectUrl()`: `route('payu.redirect')`.
    pub fn redirect_url(&self) -> laravel::Result<String> {
        route("payu.redirect")
    }

    /// `isAvailable()`: active, and holding the merchant key and salt.
    pub async fn is_available(&self) -> laravel::Result<bool> {
        Ok(is_active(Self::CODE).await? && self.has_valid_credentials().await?)
    }

    /// `getSupportedCurrencies()`: the currencies PayU settles in.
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

    /// `getMerchantKey()`.
    pub async fn merchant_key(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "merchant_key").await
    }

    /// `getMerchantSalt()`.
    pub async fn merchant_salt(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "merchant_salt").await
    }

    /// `isSandbox()`.
    pub async fn is_sandbox(&self) -> laravel::Result<bool> {
        config_flag(Self::CODE, "sandbox").await
    }

    /// `getPaymentUrl()`: PayU's test or live `_payment` URL.
    pub async fn payment_url(&self) -> laravel::Result<&'static str> {
        Ok(if self.is_sandbox().await? {
            "https://test.payu.in/_payment"
        } else {
            "https://secure.payu.in/_payment"
        })
    }

    /// `getPaymentData($cart)`: the fields posted to PayU for the cart, hash included.
    pub async fn payment_data(&self, cart: &Cart) -> laravel::Result<Value> {
        let txnid = uniqid("PAYU_");
        let amount = php::round(crate::checkout::float_or_zero(cart.base_grand_total.as_ref()), 2);
        let product_info = format!("Order #{}", cart.id);
        let firstname = cart.customer_first_name.clone().unwrap_or_default();
        let email = cart.customer_email.clone().unwrap_or_default();

        let phone = CartAddress::query()
            .filter(CartAddress::cart_id.eq(cart.id))
            .filter(CartAddress::address_type.eq(CartAddress::ADDRESS_TYPE_BILLING))
            .first()
            .await?
            .and_then(|address| address.phone)
            .unwrap_or_default();

        let hash = self
            .generate_hash(&txnid, amount, &product_info, &firstname, &email, &cart.id.to_string())
            .await?;

        Ok(json!({
            "key": self.merchant_key().await?,
            "txnid": txnid,
            "amount": amount,
            "productinfo": product_info,
            "firstname": cart.customer_first_name,
            "email": cart.customer_email,
            "phone": phone,
            "surl": route("payu.success")?,
            "furl": route("payu.failure")?,
            "curl": route("payu.cancel")?,
            "hash": hash,
            "udf1": cart.id,
        }))
    }

    /// `generateHash($txnid, $amount, $productInfo, $firstname, $email, $udf1)`: the lower case
    /// SHA-512 of `key|txnid|amount|productinfo|firstname|email|udf1||||||||||salt`.
    pub async fn generate_hash(
        &self,
        txnid: &str,
        amount: f64,
        product_info: &str,
        firstname: &str,
        email: &str,
        udf1: &str,
    ) -> laravel::Result<String> {
        let hash_string = format!(
            "{}|{txnid}|{}|{product_info}|{firstname}|{email}|{udf1}||||||||||{}",
            self.merchant_key().await?.unwrap_or_default(),
            php::float_to_string(amount),
            self.merchant_salt().await?.unwrap_or_default(),
        );

        Ok(sha512_hex(&hash_string).to_lowercase())
    }

    /// `verifyHash($response)`: whether the response's `hash` is the SHA-512 of
    /// `salt|status||||||||||udf1|email|firstname|productinfo|amount|txnid|key`.
    pub async fn verify_hash(&self, response: &Value) -> laravel::Result<bool> {
        let field = |key: &str| match response.get(key) {
            None | Some(Value::Null) => String::new(),
            Some(value) => crate::support::core::config::display(value),
        };

        let hash_string = format!(
            "{}|{}||||||||||{}|{}|{}|{}|{}|{}|{}",
            self.merchant_salt().await?.unwrap_or_default(),
            field("status"),
            field("udf1"),
            field("email"),
            field("firstname"),
            field("productinfo"),
            field("amount"),
            field("txnid"),
            field("key"),
        );

        let calculated_hash = sha512_hex(&hash_string).to_lowercase();

        Ok(hash_equals(&calculated_hash, &field("hash")))
    }

    /// `hasValidCredentials()`: the merchant key and salt are set.
    pub async fn has_valid_credentials(&self) -> laravel::Result<bool> {
        let filled = |value: Option<String>| value.is_some_and(|value| !is_empty(&Value::String(value)));

        Ok(filled(self.merchant_key().await?) && filled(self.merchant_salt().await?))
    }
}
