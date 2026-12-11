//! Port of `packages/Webkul/PayGlocal`: PayGlocal's hosted checkout, whose requests are encrypted
//! (JWE, RSA-OAEP-256 + A128CBC-HS256) for PayGlocal's public key and signed (JWS, RS256) with the
//! merchant's private key, and whose callbacks carry a JWS PayGlocal signs.

use aes::cipher::{BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use rsa::pkcs8::DecodePublicKey;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::{config_flag, config_or_trans, config_string, currency_decimal, image_or_asset, is_active, route};
use crate::models::checkout::{Cart, CartAddress};
use crate::product::data::is_empty;
use crate::support::core::{self, config::display};
use crate::support::php;

/// Port of `Webkul\PayGlocal\Payment\PayGlocal`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PayGlocal;

impl PayGlocal {
    /// `$code`.
    pub const CODE: &str = "payglocal";

    /// PayGlocal's sandbox host.
    pub const SANDBOX_URL: &str = "https://api.uat.payglocal.in";

    /// PayGlocal's production host.
    pub const PRODUCTION_URL: &str = "https://api.prod.payglocal.in";

    /// `getCode()`.
    pub fn code(&self) -> &'static str {
        Self::CODE
    }

    /// `getTitle()`: the configured title, else `payglocal::app.title`.
    pub async fn title(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "title", "payglocal::app.title").await
    }

    /// `getDescription()`: the configured description, else `payglocal::app.description`.
    pub async fn description(&self) -> laravel::Result<String> {
        config_or_trans(Self::CODE, "description", "payglocal::app.description").await
    }

    /// `getImage()`: the configured image's storage URL, else the bundled PayGlocal logo.
    pub async fn image(&self) -> laravel::Result<String> {
        image_or_asset(Self::CODE, "images/payglocal.png").await
    }

    /// `getRedirectUrl()`: `route('payglocal.redirect')`.
    pub fn redirect_url(&self) -> laravel::Result<String> {
        route("payglocal.redirect")
    }

    /// `isAvailable()`: active, and holding every credential.
    pub async fn is_available(&self) -> laravel::Result<bool> {
        Ok(is_active(Self::CODE).await? && self.has_valid_credentials().await?)
    }

    /// `getAcceptedCurrencies()`: the comma separated codes the merchant configured, trimmed.
    pub async fn accepted_currencies(&self) -> laravel::Result<Vec<String>> {
        let configured = config_string(Self::CODE, "accepted_currencies")
            .await?
            .unwrap_or_default();

        Ok(configured
            .split(',')
            .map(|code| code.trim_matches(PHP_TRIMMED).to_owned())
            .filter(|code| !is_empty(&Value::String(code.clone())))
            .collect())
    }

    /// `isCurrencySupported($currency)`, regardless of case.
    pub async fn is_currency_supported(&self, currency: &str) -> laravel::Result<bool> {
        let currency = currency.to_uppercase();

        Ok(self
            .accepted_currencies()
            .await?
            .iter()
            .any(|accepted| accepted.to_uppercase() == currency))
    }

    /// `getMerchantId()`.
    pub async fn merchant_id(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "merchant_id").await
    }

    /// `getPublicKeyId()`: the key id of PayGlocal's public key.
    pub async fn public_key_id(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "public_key_id").await
    }

    /// `getPrivateKeyId()`: the key id of the merchant's private key.
    pub async fn private_key_id(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "private_key_id").await
    }

    /// `getPayGlocalPublicKey()`: the PEM PayGlocal's tokens are verified and requests encrypted
    /// with.
    pub async fn pay_glocal_public_key(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "payglocal_public_key").await
    }

    /// `getMerchantPrivateKey()`: the PEM requests are signed with.
    pub async fn merchant_private_key(&self) -> laravel::Result<Option<String>> {
        config_string(Self::CODE, "merchant_private_key").await
    }

    /// `isSandbox()`.
    pub async fn is_sandbox(&self) -> laravel::Result<bool> {
        config_flag(Self::CODE, "sandbox").await
    }

    /// `getBaseUrl()`: the PayGlocal host of the configured environment.
    pub async fn base_url(&self) -> laravel::Result<&'static str> {
        Ok(if self.is_sandbox().await? {
            Self::SANDBOX_URL
        } else {
            Self::PRODUCTION_URL
        })
    }

    /// `hasValidCredentials()`: the merchant id, both key ids and both keys are set.
    pub async fn has_valid_credentials(&self) -> laravel::Result<bool> {
        Ok(filled(self.merchant_id().await?)
            && filled(self.public_key_id().await?)
            && filled(self.private_key_id().await?)
            && filled(self.pay_glocal_public_key().await?)
            && filled(self.merchant_private_key().await?))
    }

    /// `hasUsableKeys()`: PayGlocal's public key and the merchant's private key parse.
    ///
    /// `openssl_pkey_get_public` and `openssl_pkey_get_private` are matched by parsing the PEM:
    /// a `PUBLIC KEY` (SubjectPublicKeyInfo) for PayGlocal's, and a PKCS#8 `PRIVATE KEY` or PKCS#1
    /// `RSA PRIVATE KEY` for the merchant's, which ring only accepts for RSA keys of 2048 bits or
    /// more, the keys RS256 and RSA-OAEP-256 sign and encrypt with.
    pub async fn has_usable_keys(&self) -> laravel::Result<bool> {
        let (Some(public_key), Some(private_key)) = (
            self.pay_glocal_public_key().await?.filter(|key| filled_str(key)),
            self.merchant_private_key().await?.filter(|key| filled_str(key)),
        ) else {
            return Ok(false);
        };

        Ok(public_key_parses(&public_key) && private_key_parses(&private_key))
    }

    /// `generateMerchantTxnId($cartId)`: `PGL{cart id}T` and ten random upper case characters.
    pub fn generate_merchant_txn_id(&self, cart_id: u32) -> String {
        format!("PGL{cart_id}T{}", laravel::str::random(10).to_uppercase())
    }

    /// `parseCartId($merchantTxnId)`: the cart a merchant transaction id carries.
    pub fn parse_cart_id(&self, merchant_txn_id: Option<&str>) -> Option<u32> {
        let digits = merchant_txn_id?.strip_prefix("PGL")?;
        let end = digits.find(|character: char| !character.is_ascii_digit())?;

        if end == 0 || !digits[end..].starts_with('T') {
            return None;
        }

        // PHP's `(int)` saturates where `u32` cannot hold the id.
        Some(digits[..end].parse().unwrap_or(u32::MAX))
    }

    /// `getReportedMerchantTxnId($response)`: the merchant transaction id of a status response or
    /// of a token's claims.
    pub fn reported_merchant_txn_id(&self, response: &Value) -> Option<String> {
        reported(response, "merchantTxnId").map(display)
    }

    /// `getCapturedAmount($response)`: the amount PayGlocal reports having taken.
    pub fn captured_amount(&self, response: &Value) -> Option<f64> {
        ["Amount", "amount", "totalAmount"]
            .into_iter()
            .find_map(|key| reported(response, key).and_then(numeric))
    }

    /// `getCapturedCurrency($response)`: the currency PayGlocal reports having charged in, upper
    /// case.
    pub fn captured_currency(&self, response: &Value) -> Option<String> {
        ["txnCurrency", "currency"]
            .into_iter()
            .filter_map(|key| reported(response, key))
            .find(|currency| !is_empty(currency))
            .map(|currency| display(currency).to_uppercase())
    }

    /// `getCurrency($cart)`: the store (base) currency the cart is charged in.
    pub async fn currency(&self, cart: &Cart) -> laravel::Result<String> {
        let currency = match &cart.base_currency_code {
            Some(code) if filled_str(code) => code.clone(),
            _ => core::load().await?.base_currency_code(),
        };

        Ok(currency.to_uppercase())
    }

    /// `getCurrencyDecimal($currencyCode)`: the decimals of the named currency, else of the base
    /// currency, else two.
    pub async fn currency_decimal(&self, currency_code: Option<&str>) -> laravel::Result<u32> {
        if let Some(code) = currency_code.filter(|code| filled_str(code))
            && let Some(decimal) = currency_decimal(code).await?
        {
            return Ok(decimal);
        }

        Ok(core::load()
            .await?
            .base_currency()
            .map_or(2, |currency| currency.decimal))
    }

    /// `initiatePayment($cart, $merchantTxnId)`: starts a hosted checkout for the cart's base
    /// grand total (`POST /gl/v1/payments/initiate/paycollect`, encrypted and signed), returning
    /// PayGlocal's `data` (`redirectUrl`, `statusUrl`) with its `gid`, or `None` when PayGlocal
    /// refuses or sends nowhere to redirect to.
    pub async fn initiate_payment(&self, cart: &Cart, merchant_txn_id: &str) -> laravel::Result<Option<Value>> {
        let currency = self.currency(cart).await?;

        let payload = json!({
            "merchantTxnId": merchant_txn_id,
            "paymentData": {
                "totalAmount": self.format_amount(crate::checkout::float_or_zero(cart.base_grand_total.as_ref()), Some(&currency)).await?,
                "txnCurrency": currency,
                "billingData": self.prepare_billing_data(cart).await?,
            },
            "merchantCallbackURL": route("payglocal.callback")?,
        });

        let Some(response) = self.post("/gl/v1/payments/initiate/paycollect", &payload).await? else {
            return Ok(None);
        };

        let Some(Value::Object(data)) = response.get("data") else {
            return Ok(None);
        };

        if data.get("redirectUrl").is_none_or(is_empty) {
            return Ok(None);
        }

        let mut data = data.clone();
        data.insert("gid".to_owned(), response.get("gid").cloned().unwrap_or(Value::Null));

        Ok(Some(Value::Object(data)))
    }

    /// `getTransactionStatus($statusUrl)`: the body of the status URL, `None` without a URL or when
    /// it cannot be read.
    pub async fn transaction_status(&self, status_url: Option<&str>) -> laravel::Result<Option<Value>> {
        let Some(status_url) = status_url.filter(|url| filled_str(url)) else {
            return Ok(None);
        };

        match client::get(status_url).accept_json().await {
            Ok(response) if response.failed() => Ok(None),
            Ok(response) => Ok(response.json::<Value>().ok().filter(|body| !body.is_null())),
            Err(error) => {
                laravel::report(error);

                Ok(None)
            }
        }
    }

    /// `request('POST', $endpoint, $payload)`: the payload encrypted into a JWE body, sent with
    /// the JWS of it as `x-gl-token-external`, `None` when PayGlocal refuses or cannot be reached.
    /// PayGlocal is only ever posted to, so the method is not a parameter here.
    async fn post(&self, endpoint: &str, payload: &Value) -> laravel::Result<Option<Value>> {
        let merchant_id = self.merchant_id().await?.unwrap_or_default();
        let jwe = encrypt(
            payload,
            &self.pay_glocal_public_key().await?.unwrap_or_default(),
            &self.public_key_id().await?.unwrap_or_default(),
            &merchant_id,
        )?;
        let jws = sign(
            &jwe,
            &self.merchant_private_key().await?.unwrap_or_default(),
            &self.private_key_id().await?.unwrap_or_default(),
            &merchant_id,
        )?;

        match client::post(format!("{}{endpoint}", self.base_url().await?))
            .header("x-gl-token-external", jws)
            .body(jwe, "text/plain")
            .await
        {
            Ok(response) if response.failed() => Ok(None),
            Ok(response) => Ok(response.json::<Value>().ok().filter(|body| !body.is_null())),
            Err(error) => {
                laravel::report(error);

                Ok(None)
            }
        }
    }

    /// `formatAmount($amount, $currencyCode)`: the amount with the currency's decimals, a dot and
    /// no thousands separator.
    async fn format_amount(&self, amount: f64, currency_code: Option<&str>) -> laravel::Result<String> {
        let decimals = self.currency_decimal(currency_code).await?;

        Ok(php::number_format(amount, decimals as usize, ".", ""))
    }

    /// `prepareBillingData($cart)`: the billing address's filled fields, the customer's email
    /// standing in for the address's.
    async fn prepare_billing_data(&self, cart: &Cart) -> laravel::Result<Value> {
        let Some(address) = CartAddress::query()
            .filter(CartAddress::cart_id.eq(cart.id))
            .filter(CartAddress::address_type.eq(CartAddress::ADDRESS_TYPE_BILLING))
            .first()
            .await?
        else {
            return Ok(Value::Array(Vec::new()));
        };

        let fields = [
            ("firstName", Some(address.first_name)),
            ("lastName", Some(address.last_name)),
            ("emailId", address.email.or_else(|| cart.customer_email.clone())),
            ("phoneNumber", address.phone),
            ("addressStreet1", Some(address.address)),
            ("addressCity", Some(address.city)),
            ("addressState", address.state),
            ("addressPostalCode", address.postcode),
            ("addressCountry", address.country),
        ];

        let billing: Map<String, Value> = fields
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_owned(), Value::String(value?))))
            .filter(|(_, value)| !is_empty(value))
            .collect();

        Ok(if billing.is_empty() {
            Value::Array(Vec::new())
        } else {
            Value::Object(billing)
        })
    }
}

/// The characters PHP's `trim` strips.
const PHP_TRIMMED: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

/// `! empty($value)` of a configured string.
fn filled(value: Option<String>) -> bool {
    value.is_some_and(|value| filled_str(&value))
}

/// `! empty($value)` of a string.
fn filled_str(value: &str) -> bool {
    !is_empty(&Value::String(value.to_owned()))
}

/// `$response['data'][$key] ?? $response[$key] ?? null`.
fn reported<'a>(response: &'a Value, key: &str) -> Option<&'a Value> {
    response
        .get("data")
        .and_then(|data| data.get(key))
        .filter(|value| !value.is_null())
        .or_else(|| response.get(key).filter(|value| !value.is_null()))
}

/// `is_numeric($value) ? (float) $value : null`.
fn numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(string) => {
            let trimmed = string.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
            let trimmed = trimmed.trim_end_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);

            let looks_numeric = !trimmed.is_empty()
                && trimmed.chars().any(|character| character.is_ascii_digit())
                && trimmed
                    .chars()
                    .all(|character| character.is_ascii_digit() || matches!(character, '.' | 'e' | 'E' | '+' | '-'));

            looks_numeric
                .then(|| trimmed.parse::<f64>().ok())
                .flatten()
                .filter(|number| number.is_finite())
        }
        _ => None,
    }
}

/// `openssl_pkey_get_public($pem) !== false`, for a SubjectPublicKeyInfo PEM.
fn public_key_parses(pem: &str) -> bool {
    match pem_rfc7468::decode_vec(pem.trim().as_bytes()) {
        Ok(("PUBLIC KEY", der)) => spki::SubjectPublicKeyInfoRef::try_from(der.as_slice()).is_ok(),
        _ => false,
    }
}

/// `openssl_pkey_get_private($pem) !== false`, for a PKCS#8 or PKCS#1 RSA private key PEM.
fn private_key_parses(pem: &str) -> bool {
    match pem_rfc7468::decode_vec(pem.trim().as_bytes()) {
        Ok(("PRIVATE KEY", der)) => RsaKeyPair::from_pkcs8(&der).is_ok(),
        Ok(("RSA PRIVATE KEY", der)) => RsaKeyPair::from_der(&der).is_ok(),
        _ => false,
    }
}

/// `Crypto::verify($token)`: the claims of a compact JWS that PayGlocal signed (RS256) with the
/// key the store holds as PayGlocal's, `None` when the token is malformed, names another
/// algorithm or does not verify.
pub async fn verify(token: &str) -> laravel::Result<Option<Value>> {
    let public_key = PayGlocal.pay_glocal_public_key().await?.unwrap_or_default();

    Ok(match verify_with_key(token, &public_key) {
        Ok(claims) => claims,
        Err(error) => {
            laravel::report(laravel::Error::msg(error));

            None
        }
    })
}

/// The body of `Crypto::verify`'s `try`: `Err` where the JOSE library throws, `Ok(None)` where the
/// signature does not match.
fn verify_with_key(token: &str, public_key: &str) -> Result<Option<Value>, String> {
    let decode = |part: &str| {
        URL_SAFE_NO_PAD
            .decode(part.trim_end_matches('='))
            .map_err(|error| error.to_string())
    };

    let der = match pem_rfc7468::decode_vec(public_key.trim().as_bytes()) {
        Ok(("PUBLIC KEY", der)) => der,
        _ => return Err("Unable to load the key.".to_owned()),
    };
    let spki = spki::SubjectPublicKeyInfoRef::try_from(der.as_slice()).map_err(|error| error.to_string())?;
    let rsa_public_key = spki.subject_public_key.raw_bytes().to_vec();

    let parts: Vec<&str> = token.split('.').collect();
    let [header, payload, signature] = parts[..] else {
        return Err("Unsupported input".to_owned());
    };

    let protected: Value = serde_json::from_slice(&decode(header)?).map_err(|error| error.to_string())?;
    let claims = decode(payload)?;
    let signature = decode(signature)?;

    if protected["alg"].as_str() != Some("RS256") {
        return Err(format!(
            "The algorithm \"{}\" is not supported.",
            display(&protected["alg"])
        ));
    }

    let signing_input = format!("{header}.{payload}");
    let verified =
        ring::signature::UnparsedPublicKey::new(&ring::signature::RSA_PKCS1_2048_8192_SHA256, rsa_public_key)
            .verify(signing_input.as_bytes(), &signature)
            .is_ok();

    if !verified {
        return Ok(None);
    }

    // `json_decode($payload, true)`: anything but an object or a list is no claims.
    Ok(serde_json::from_slice::<Value>(&claims)
        .ok()
        .filter(|claims| claims.is_object() || claims.is_array()))
}

/// `Crypto::TOKEN_EXPIRY`: PayGlocal reads `exp` as a lifetime in milliseconds, not a time.
const TOKEN_EXPIRY: u64 = 300_000;

/// `Crypto::DIGEST_ALGORITHM`: the digest named in the JWS payload.
const DIGEST_ALGORITHM: &str = "SHA-256";

/// `Crypto::encrypt($payload)`: the payload as a compact JWE for PayGlocal's public key, the
/// content encryption key wrapped with RSA-OAEP-256 and the content sealed with A128CBC-HS256
/// (RFC 7516, RFC 7518 §5.2.3), as web-token's `JWEBuilder` builds it.
fn encrypt(payload: &Value, public_key: &str, public_key_id: &str, merchant_id: &str) -> laravel::Result<String> {
    let header = php::json_encode(&json!({
        "alg": "RSA-OAEP-256",
        "enc": "A128CBC-HS256",
        "kid": public_key_id,
        "iat": timestamp(),
        "exp": TOKEN_EXPIRY,
        "issued-by": merchant_id,
    }));
    let protected = base64url(header.as_bytes());

    let random = SystemRandom::new();
    let mut content_key = [0u8; 32];
    let mut iv = [0u8; 16];
    random
        .fill(&mut content_key)
        .map_err(|_| laravel::Error::msg("no randomness for the JWE key"))?;
    random
        .fill(&mut iv)
        .map_err(|_| laravel::Error::msg("no randomness for the JWE IV"))?;
    let (mac_key, encryption_key) = content_key.split_at(16);

    let wrapped_key = rsa::PublicKey::from_public_key_pem(public_key.trim())
        .map_err(crypto_error)?
        .oaep_encrypt::<Sha256>(&content_key)
        .map_err(crypto_error)?;

    let ciphertext = cbc::Encryptor::<aes::Aes128>::new_from_slices(encryption_key, &iv)
        .map_err(crypto_error)?
        .encrypt_padded_vec::<Pkcs7>(php::json_encode(payload).as_bytes());

    let additional_data = protected.as_bytes();
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(mac_key).map_err(crypto_error)?;
    mac.update(additional_data);
    mac.update(&iv);
    mac.update(&ciphertext);
    mac.update(&((additional_data.len() as u64) * 8).to_be_bytes());
    let tag = mac.finalize().into_bytes();

    Ok([
        protected,
        base64url(&wrapped_key),
        base64url(&iv),
        base64url(&ciphertext),
        base64url(&tag[..16]),
    ]
    .join("."))
}

/// `Crypto::sign($jwe)`: the compact JWS (RS256) of a SHA-256 digest of the JWE, signed with the
/// merchant's private key, which PayGlocal reads from `x-gl-token-external`.
fn sign(jwe: &str, private_key: &str, private_key_id: &str, merchant_id: &str) -> laravel::Result<String> {
    let header = php::json_encode(&json!({
        "alg": "RS256",
        "kid": private_key_id,
        "x-gl-merchantId": merchant_id,
        "issued-by": merchant_id,
        "is-digested": "true",
        "x-gl-enc": "true",
    }));
    let payload = php::json_encode(&json!({
        "digest": STANDARD.encode(Sha256::digest(jwe.as_bytes())),
        "digestAlgorithm": DIGEST_ALGORITHM,
        "iat": timestamp(),
        "exp": TOKEN_EXPIRY,
    }));
    let signing_input = format!("{}.{}", base64url(header.as_bytes()), base64url(payload.as_bytes()));

    let key = match pem_rfc7468::decode_vec(private_key.trim().as_bytes()) {
        Ok(("PRIVATE KEY", der)) => RsaKeyPair::from_pkcs8(&der),
        Ok(("RSA PRIVATE KEY", der)) => RsaKeyPair::from_der(&der),
        _ => {
            return Err(laravel::Error::msg(
                "the merchant private key is not an RSA private key",
            ));
        }
    }
    .map_err(crypto_error)?;

    let mut signature = vec![0u8; key.public().modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signing_input.as_bytes(),
        &mut signature,
    )
    .map_err(|_| laravel::Error::msg("RS256 signing failed"))?;

    Ok(format!("{signing_input}.{}", base64url(&signature)))
}

/// `Crypto::timestamp()`: the current epoch in milliseconds, as a string (`microtime`, the
/// system clock, not the application's).
fn timestamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default()
        .to_string()
}

fn crypto_error(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

/// Base64url without padding, as JOSE serializes every part.
fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Port of `Webkul\PayGlocal\Enums\PayGlocalPaymentStatus`: the transaction statuses PayGlocal
/// reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayGlocalPaymentStatus {
    InProgress,
    SentForCapture,
    Abandoned,
    IssuerDecline,
    CustomerCancelled,
    AuthenticationTimeout,
    GeneralDecline,
    RequestError,
    SystemError,
}

impl PayGlocalPaymentStatus {
    const ALL: [Self; 9] = [
        Self::InProgress,
        Self::SentForCapture,
        Self::Abandoned,
        Self::IssuerDecline,
        Self::CustomerCancelled,
        Self::AuthenticationTimeout,
        Self::GeneralDecline,
        Self::RequestError,
        Self::SystemError,
    ];

    /// `->value`: the status as PayGlocal spells it.
    pub fn value(self) -> &'static str {
        match self {
            Self::InProgress => "INPROGRESS",
            Self::SentForCapture => "SENT_FOR_CAPTURE",
            Self::Abandoned => "ABANDONED",
            Self::IssuerDecline => "ISSUER_DECLINE",
            Self::CustomerCancelled => "CUSTOMER_CANCELLED",
            Self::AuthenticationTimeout => "AUTHENTICATION_TIMEOUT",
            Self::GeneralDecline => "GENERAL_DECLINE",
            Self::RequestError => "REQUEST_ERROR",
            Self::SystemError => "SYSTEM_ERROR",
        }
    }

    /// `tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.value() == value)
    }

    /// `isSuccessful()`: the payment was captured, which only `SENT_FOR_CAPTURE` means.
    pub fn is_successful(self) -> bool {
        self == Self::SentForCapture
    }
}
