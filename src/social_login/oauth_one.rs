//! Port of `Laravel\Socialite\One\TwitterProvider` over `League\OAuth1\Client\Server\Twitter`:
//! the OAuth 1.0a three-legged flow, signed with HMAC-SHA1.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::http::client;
use laravel::session::Session;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::oauth_two::{build_query, json_decode};
use super::{Credentials, SocialUser, random};
use crate::support::core::config::display;
use crate::support::php::{rawurldecode, rawurlencode};
use crate::support::routes::parse_query;

/// `Twitter::urlTemporaryCredentials` (no application scope is configured).
const TEMPORARY_CREDENTIALS_URL: &str = "https://api.twitter.com/oauth/request_token";

/// `Twitter::urlAuthorization`.
const AUTHORIZATION_URL: &str = "https://api.twitter.com/oauth/authenticate";

/// `Twitter::urlTokenCredentials`.
const TOKEN_CREDENTIALS_URL: &str = "https://api.twitter.com/oauth/access_token";

/// `Twitter::urlUserDetails`.
const USER_DETAILS_URL: &str = "https://api.twitter.com/1.1/account/verify_credentials.json?include_email=true";

/// The session key the temporary credentials wait under between the redirect and the callback.
const TEMPORARY_CREDENTIALS_KEY: &str = "oauth.temp";

/// `TemporaryCredentials` and `TokenCredentials`: an identifier and its secret.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct TokenPair {
    identifier: String,
    secret: String,
}

/// The Twitter OAuth 1 server with the store's client credentials.
pub struct Twitter {
    identifier: String,
    secret: String,
    callback_uri: String,
}

impl Twitter {
    /// Port of `Server::createClientCredentials` over `SocialiteManager::formatConfig`: the
    /// client id and secret are required.
    pub(super) fn new(credentials: Credentials) -> laravel::Result<Self> {
        let identifier = credentials
            .client_id
            .ok_or_else(|| laravel::Error::msg("Missing client credentials key [identifier] from options."))?;
        let secret = credentials
            .client_secret
            .ok_or_else(|| laravel::Error::msg("Missing client credentials key [secret] from options."))?;

        Ok(Self {
            identifier,
            secret,
            callback_uri: credentials.redirect,
        })
    }

    /// Port of `One\AbstractProvider::redirect`: temporary credentials, kept in the session, and
    /// the address authorizing them.
    pub async fn redirect(&self, session: &Session) -> laravel::Result<String> {
        let temporary = self.temporary_credentials().await?;

        session.put(TEMPORARY_CREDENTIALS_KEY, &temporary);

        Ok(format!(
            "{AUTHORIZATION_URL}?{}",
            build_query(&[("oauth_token", Some(temporary.identifier.as_str()))])
        ))
    }

    /// Port of `One\TwitterProvider::user`: the verifier checked, the temporary credentials
    /// exchanged for token credentials, and the account they belong to.
    pub async fn user(&self, session: &Session, input: &Value) -> laravel::Result<SocialUser> {
        if input.get("oauth_token").is_none() || input.get("oauth_verifier").is_none() {
            return Err(laravel::Error::msg("Invalid request. Missing OAuth verifier."));
        }

        let temporary = session
            .get::<TokenPair>(TEMPORARY_CREDENTIALS_KEY)
            .ok_or_else(|| laravel::Error::msg("Missing temporary OAuth credentials."))?;

        let token = self
            .token_credentials(
                &temporary,
                &display(&input["oauth_token"]),
                &display(&input["oauth_verifier"]),
            )
            .await?;

        let data = self.fetch_user_details(&token).await?;

        let field = |name: &str| data.get(name).filter(|value| !value.is_null()).map(display);

        Ok(SocialUser {
            id: field("id_str").unwrap_or_default(),
            name: field("name").unwrap_or_default(),
            email: field("email").unwrap_or_default(),
        })
    }

    /// Port of `Server::getTemporaryCredentials`.
    async fn temporary_credentials(&self) -> laravel::Result<TokenPair> {
        let mut parameters = self.base_protocol_parameters();
        parameters.push(("oauth_callback".to_owned(), self.callback_uri.clone()));

        let signature = self.sign(TEMPORARY_CREDENTIALS_URL, &parameters, "POST", None);
        parameters.push(("oauth_signature".to_owned(), signature));

        let response = client::post(TEMPORARY_CREDENTIALS_URL)
            .header("Authorization", normalize_protocol_parameters(&parameters))
            .await?;

        if response.failed() {
            return Err(laravel::Error::msg(format!(
                "Received HTTP status code [{}] with message \"{}\" when getting temporary credentials.",
                response.status().as_u16(),
                response.text()
            )));
        }

        let data = parse_query(&response.text());

        if data.is_empty() {
            return Err(laravel::Error::msg("Unable to parse temporary credentials response."));
        }

        if data.get("oauth_callback_confirmed").map(display).as_deref() != Some("true") {
            return Err(laravel::Error::msg("Error in retrieving temporary credentials."));
        }

        Ok(TokenPair {
            identifier: data.get("oauth_token").map(display).unwrap_or_default(),
            secret: data.get("oauth_token_secret").map(display).unwrap_or_default(),
        })
    }

    /// Port of `Server::getTokenCredentials`: the callback must return the stored temporary
    /// identifier.
    async fn token_credentials(
        &self,
        temporary: &TokenPair,
        temporary_identifier: &str,
        verifier: &str,
    ) -> laravel::Result<TokenPair> {
        if temporary_identifier != temporary.identifier {
            return Err(laravel::Error::msg(
                "Temporary identifier passed back by server does not match that of stored temporary credentials.
                Potential man-in-the-middle.",
            ));
        }

        let body = [("oauth_verifier".to_owned(), verifier.to_owned())];

        let header = self.protocol_header("POST", TOKEN_CREDENTIALS_URL, temporary, &body);

        let response = client::post(TOKEN_CREDENTIALS_URL)
            .header("Authorization", header)
            .form(body.to_vec())
            .await?;

        if response.failed() {
            return Err(laravel::Error::msg(format!(
                "Received HTTP status code [{}] with message \"{}\" when getting token credentials.",
                response.status().as_u16(),
                response.text()
            )));
        }

        let data = parse_query(&response.text());

        if data.is_empty() {
            return Err(laravel::Error::msg("Unable to parse token credentials response."));
        }

        if let Some(error) = data.get("error") {
            return Err(laravel::Error::msg(format!(
                "Error [{}] in retrieving token credentials.",
                display(error)
            )));
        }

        Ok(TokenPair {
            identifier: data.get("oauth_token").map(display).unwrap_or_default(),
            secret: data.get("oauth_token_secret").map(display).unwrap_or_default(),
        })
    }

    /// Port of `Server::fetchUserDetails` (JSON responses).
    async fn fetch_user_details(&self, token: &TokenPair) -> laravel::Result<Map<String, Value>> {
        let header = self.protocol_header("GET", USER_DETAILS_URL, token, &[]);

        let response = client::get(USER_DETAILS_URL).header("Authorization", header).await?;

        if response.failed() {
            return Err(laravel::Error::msg(format!(
                "Received error [{}] with status code [{}] when retrieving token credentials.",
                response.text(),
                response.status().as_u16()
            )));
        }

        match json_decode(&response.text()) {
            Value::Object(data) => Ok(data),
            _ => Err(laravel::Error::msg("The user details are not a JSON object.")),
        }
    }

    /// Port of `Server::baseProtocolParameters`.
    fn base_protocol_parameters(&self) -> Vec<(String, String)> {
        vec![
            ("oauth_consumer_key".to_owned(), self.identifier.clone()),
            ("oauth_nonce".to_owned(), random(32)),
            ("oauth_signature_method".to_owned(), "HMAC-SHA1".to_owned()),
            (
                "oauth_timestamp".to_owned(),
                laravel::now().timestamp().as_second().to_string(),
            ),
            ("oauth_version".to_owned(), "1.0".to_owned()),
        ]
    }

    /// Port of `Server::protocolHeader`: the protocol parameters for the credentials, signed
    /// along with the body.
    fn protocol_header(&self, method: &str, uri: &str, credentials: &TokenPair, body: &[(String, String)]) -> String {
        let mut parameters = self.base_protocol_parameters();
        parameters.push(("oauth_token".to_owned(), credentials.identifier.clone()));

        let mut signed = parameters.clone();
        signed.extend(body.iter().cloned());

        let signature = self.sign(uri, &signed, method, Some(credentials));
        parameters.push(("oauth_signature".to_owned(), signature));

        normalize_protocol_parameters(&parameters)
    }

    /// Port of `HmacSha1Signature::sign`: the base string signed with the client secret and the
    /// credentials' secret.
    fn sign(
        &self,
        uri: &str,
        parameters: &[(String, String)],
        method: &str,
        credentials: Option<&TokenPair>,
    ) -> String {
        let mut key = format!("{}&", rawurlencode(&self.secret));

        if let Some(credentials) = credentials {
            key.push_str(&rawurlencode(&credentials.secret));
        }

        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key.as_bytes());

        STANDARD.encode(ring::hmac::sign(&key, base_string(uri, method, parameters).as_bytes()))
    }
}

/// Port of `EncodesUrl::baseString`: the method, the address without its query, and every query
/// and protocol parameter normalized, sorted by name and encoded.
fn base_string(uri: &str, method: &str, parameters: &[(String, String)]) -> String {
    let (address, query) = uri.split_once('?').unwrap_or((uri, ""));
    let address = address.split('#').next().unwrap_or_default();

    let mut data: Vec<(String, String)> = Vec::new();

    let mut set = |key: String, value: String| match data.iter_mut().find(|(name, _)| *name == key) {
        Some(entry) => entry.1 = value,
        None => data.push((key, value)),
    };

    for (key, value) in parse_query(query) {
        set(key, display(&value));
    }

    for (key, value) in parameters {
        set(key.clone(), value.clone());
    }

    let mut data: Vec<(String, String)> = data
        .into_iter()
        .map(|(key, value)| (rawurlencode(&rawurldecode(&key)), rawurlencode(&rawurldecode(&value))))
        .collect();

    data.sort_by(|(first, _), (second, _)| first.cmp(second));

    let query_string = data
        .iter()
        .map(|(key, value)| rawurlencode(&format!("{key}={value}")))
        .collect::<Vec<_>>()
        .join("%26");

    format!("{}&{}&{query_string}", rawurlencode(method), rawurlencode(address))
}

/// Port of `Server::normalizeProtocolParameters`: the `Authorization` header value.
fn normalize_protocol_parameters(parameters: &[(String, String)]) -> String {
    let parameters: Vec<String> = parameters
        .iter()
        .map(|(key, value)| format!("{}=\"{}\"", rawurlencode(key), rawurlencode(value)))
        .collect();

    format!("OAuth {}", parameters.join(", "))
}
