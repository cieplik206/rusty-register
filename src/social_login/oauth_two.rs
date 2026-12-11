//! Port of `Laravel\Socialite\Two\AbstractProvider` and the OAuth 2 providers Bagisto enables:
//! `GoogleProvider`, `FacebookProvider`, `GithubProvider` and `LinkedInOpenIdProvider`.

use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use laravel::http::client;
use laravel::session::Session;
use serde_json::Value;

use super::{Credentials, SocialUser, jwt, random};
use crate::support::core::config::{display, is_truthy};
use crate::support::routes::urlencode;

/// The OAuth 2 providers of `LoginController::PROVIDERS`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Google,
    Facebook,
    GitHub,
    LinkedInOpenId,
}

/// `FacebookProvider::$graphUrl` and `$version`.
const FACEBOOK_GRAPH_URL: &str = "https://graph.facebook.com";
const FACEBOOK_VERSION: &str = "v23.0";

/// `FacebookProvider::$fields`.
const FACEBOOK_FIELDS: [&str; 6] = ["name", "email", "gender", "verified", "link", "picture.width(1920)"];

impl Kind {
    /// The provider's `$scopes`.
    fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Google | Self::LinkedInOpenId => &["openid", "profile", "email"],
            Self::Facebook => &["email"],
            Self::GitHub => &["user:email"],
        }
    }

    /// The provider's `$scopeSeparator`.
    fn scope_separator(self) -> &'static str {
        match self {
            Self::Google | Self::LinkedInOpenId => " ",
            Self::Facebook | Self::GitHub => ",",
        }
    }

    /// The provider's `getAuthUrl` base.
    fn auth_url(self) -> String {
        match self {
            Self::Google => "https://accounts.google.com/o/oauth2/auth".to_owned(),
            Self::Facebook => format!("https://www.facebook.com/{FACEBOOK_VERSION}/dialog/oauth"),
            Self::GitHub => "https://github.com/login/oauth/authorize".to_owned(),
            Self::LinkedInOpenId => "https://www.linkedin.com/oauth/v2/authorization".to_owned(),
        }
    }

    /// The provider's `getTokenUrl`.
    fn token_url(self) -> String {
        match self {
            Self::Google => "https://www.googleapis.com/oauth2/v4/token".to_owned(),
            Self::Facebook => format!("{FACEBOOK_GRAPH_URL}/{FACEBOOK_VERSION}/oauth/access_token"),
            Self::GitHub => "https://github.com/login/oauth/access_token".to_owned(),
            Self::LinkedInOpenId => "https://www.linkedin.com/oauth/v2/accessToken".to_owned(),
        }
    }
}

/// An OAuth 2 provider configured with the store's credentials (`SocialiteManager::buildProvider`).
pub struct Provider {
    kind: Kind,
    client_id: Option<String>,
    client_secret: Option<String>,
    redirect_url: String,
}

impl Provider {
    pub(super) fn new(kind: Kind, credentials: Credentials) -> Self {
        Self {
            kind,
            client_id: credentials.client_id,
            client_secret: credentials.client_secret,
            redirect_url: credentials.redirect,
        }
    }

    /// Port of `AbstractProvider::redirect`: a fresh `state` kept in the session and the
    /// provider's authorization address carrying it.
    pub fn redirect(&self, session: &Session) -> String {
        let state = random(40);

        session.put("state", &state);

        self.build_auth_url_from_base(&self.kind.auth_url(), &state)
    }

    /// Port of `AbstractProvider::buildAuthUrlFromBase` with `getCodeFields`, encoded as
    /// `http_build_query(..., PHP_QUERY_RFC1738)`.
    fn build_auth_url_from_base(&self, url: &str, state: &str) -> String {
        let scope = self.kind.scopes().join(self.kind.scope_separator());

        let fields = [
            ("client_id", self.client_id.as_deref()),
            ("redirect_uri", Some(self.redirect_url.as_str())),
            ("scope", Some(scope.as_str())),
            ("response_type", Some("code")),
            ("state", Some(state)),
        ];

        format!("{url}?{}", build_query(&fields))
    }

    /// Port of `AbstractProvider::user`: the state checked, the code exchanged for an access
    /// token, and the user the token belongs to.
    pub async fn user(&self, session: &Session, input: &Value) -> laravel::Result<SocialUser> {
        if self.has_invalid_state(session, input) {
            return Err(laravel::Error::msg("InvalidStateException"));
        }

        let code = input.get("code").filter(|code| !code.is_null()).map(display);

        let response = self.access_token_response(code.as_deref()).await?;

        let token = response.get("access_token").map(display).unwrap_or_default();

        let user = self.user_by_token(&token).await?;

        Ok(self.map_user_to_object(&user))
    }

    /// Port of `AbstractProvider::hasInvalidState`: the session's state, pulled, must match the
    /// callback's.
    fn has_invalid_state(&self, session: &Session, input: &Value) -> bool {
        let state = session
            .pull::<Value>("state")
            .map(|state| display(&state))
            .unwrap_or_default();

        let given = input.get("state").map(display).unwrap_or_default();

        state.is_empty() || state != given
    }

    /// Port of `AbstractProvider::getAccessTokenResponse` (and `FacebookProvider`'s, which sends
    /// no `Accept` header): the token endpoint's JSON answer to the code.
    async fn access_token_response(&self, code: Option<&str>) -> laravel::Result<Value> {
        let fields: Vec<(&str, &str)> = [
            ("grant_type", Some("authorization_code")),
            ("client_id", self.client_id.as_deref()),
            ("client_secret", self.client_secret.as_deref()),
            ("code", code),
            ("redirect_uri", Some(self.redirect_url.as_str())),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect();

        let mut request = client::post(self.kind.token_url());

        if self.kind != Kind::Facebook {
            request = request.header("Accept", "application/json");
        }

        let response = request.form(fields).ensure_successful().await?;

        Ok(json_decode(&response.text()))
    }

    /// Port of the provider's `getUserByToken`.
    async fn user_by_token(&self, token: &str) -> laravel::Result<Value> {
        match self.kind {
            Kind::Google => self.google_user(token).await,
            Kind::Facebook => self.facebook_user(token).await,
            Kind::GitHub => self.github_user(token).await,
            Kind::LinkedInOpenId => {
                let response = client::get("https://api.linkedin.com/v2/userinfo")
                    .header("Authorization", format!("Bearer {token}"))
                    .header("X-RestLi-Protocol-Version", "2.0.0")
                    .query([(
                        "projection",
                        "(sub,email,email_verified,name,given_name,family_name,picture)",
                    )])
                    .ensure_successful()
                    .await?;

                Ok(json_decode(&response.text()))
            }
        }
    }

    /// Port of `GoogleProvider::getUserByToken`: an ID token is verified against Google's keys,
    /// an access token is exchanged for the user info.
    async fn google_user(&self, token: &str) -> laravel::Result<Value> {
        if token.matches('.').count() == 2 && token.len() > 100 {
            return self
                .google_user_from_jwt(token)
                .await
                .map_err(|error| laravel::Error::msg(format!("Failed to verify Google JWT token: {error}")));
        }

        let response = client::get("https://www.googleapis.com/oauth2/v3/userinfo")
            .query([("prettyPrint", "false")])
            .header("Accept", "application/json")
            .header("Authorization", format!("Bearer {token}"))
            .ensure_successful()
            .await?;

        Ok(json_decode(&response.text()))
    }

    /// Port of `GoogleProvider::getUserFromJwtToken`: the ID token's claims, issued by Google for
    /// this client.
    async fn google_user_from_jwt(&self, id_token: &str) -> laravel::Result<Value> {
        let keys = client::get("https://www.googleapis.com/oauth2/v3/certs")
            .ensure_successful()
            .await?;

        let user = jwt::decode_with_key_set(id_token, &json_decode(&keys.text()))?;

        if user.get("iss").and_then(Value::as_str) != Some("https://accounts.google.com") {
            return Err(laravel::Error::msg("Invalid ID token issuer."));
        }

        if user.get("aud").and_then(Value::as_str) != self.client_id.as_deref() || self.client_id.is_none() {
            return Err(laravel::Error::msg("Invalid ID token audience."));
        }

        Ok(Value::Object(user))
    }

    /// Port of `FacebookProvider::getUserByToken`: an OIDC token when its header names a key,
    /// else the Graph API's `me` for the access token.
    async fn facebook_user(&self, token: &str) -> laravel::Result<Value> {
        if let Some(kid) = oidc_kid(token) {
            return self.facebook_user_by_oidc_token(token, &kid).await;
        }

        let mut params = vec![
            ("access_token", token.to_owned()),
            ("fields", FACEBOOK_FIELDS.join(",")),
        ];

        if let Some(secret) = self.client_secret.as_deref().filter(|secret| !secret.is_empty()) {
            params.push(("appsecret_proof", hmac_sha256_hex(token, secret)));
        }

        let response = client::get(format!("{FACEBOOK_GRAPH_URL}/{FACEBOOK_VERSION}/me"))
            .header("Accept", "application/json")
            .query(params)
            .ensure_successful()
            .await?;

        Ok(json_decode(&response.text()))
    }

    /// Port of `FacebookProvider::getUserByOIDCToken`: the token verified against Facebook's key,
    /// for this client, issued by Facebook and carrying the expected nonce.
    async fn facebook_user_by_oidc_token(&self, token: &str, kid: &str) -> laravel::Result<Value> {
        let keys = client::get("https://limited.facebook.com/.well-known/oauth/openid/jwks/")
            .ensure_successful()
            .await?;

        let keys = json_decode(&keys.text());

        let key = keys["keys"]
            .as_array()
            .and_then(|keys| keys.iter().find(|key| key["kid"].as_str() == Some(kid)))
            .ok_or_else(|| laravel::Error::msg("The OIDC token's key is not published."))?;

        let data = jwt::decode_with_key(token, key)?;

        if data.get("aud").and_then(Value::as_str) != self.client_id.as_deref() || self.client_id.is_none() {
            return Err(laravel::Error::msg("Token has incorrect audience."));
        }

        if data.get("iss").and_then(Value::as_str) != Some("https://www.facebook.com") {
            return Err(laravel::Error::msg("Token has incorrect issuer."));
        }

        // `getExpectedNonce()`: the callback neither sets a nonce (`withNonce`) nor passes one
        // (`with(['nonce' => ...])`), so no OIDC token's nonce can match.
        Err(laravel::Error::msg("Token has incorrect nonce."))
    }

    /// Port of `GithubProvider::getUserByToken`: the user, with the primary verified address of
    /// their emails since the `user:email` scope is asked.
    async fn github_user(&self, token: &str) -> laravel::Result<Value> {
        let response = github_request("https://api.github.com/user", token)
            .ensure_successful()
            .await?;

        let mut user = json_decode(&response.text());

        if self.kind.scopes().contains(&"user:email") {
            let email = github_email(token).await.map_or(Value::Null, Value::String);

            if let Value::Object(map) = &mut user {
                map.insert("email".to_owned(), email);
            }
        }

        Ok(user)
    }

    /// Port of the provider's `mapUserToObject`: the id, name and email of the user.
    fn map_user_to_object(&self, user: &Value) -> SocialUser {
        let field = |name: &str| user.get(name).filter(|value| !value.is_null()).map(display);

        let id = match self.kind {
            Kind::Google | Kind::LinkedInOpenId => field("sub"),
            Kind::Facebook | Kind::GitHub => field("id"),
        };

        SocialUser {
            id: id.unwrap_or_default(),
            name: field("name").unwrap_or_default(),
            email: field("email").unwrap_or_default(),
        }
    }
}

/// `GithubProvider::getRequestOptions`.
fn github_request(url: &str, token: &str) -> client::PendingRequest {
    client::get(url)
        .header("Accept", "application/vnd.github.v3+json")
        .header("Authorization", format!("token {token}"))
}

/// Port of `GithubProvider::getEmailByToken`: the primary verified address, none when the
/// emails can't be read.
async fn github_email(token: &str) -> Option<String> {
    let response = github_request("https://api.github.com/user/emails", token)
        .ensure_successful()
        .await
        .ok()?;

    json_decode(&response.text())
        .as_array()?
        .iter()
        .find(|email| is_truthy(&email["primary"]) && is_truthy(&email["verified"]))
        .map(|email| display(&email["email"]))
}

/// The `kid` of the token's header as `FacebookProvider::getUserByOIDCToken` reads it:
/// `json_decode(base64_decode(explode('.', $token)[0]), true)['kid'] ?? null`.
fn oidc_kid(token: &str) -> Option<String> {
    let header = token.split('.').next().unwrap_or_default();

    let header: Value = serde_json::from_slice(&php_base64_decode(header)).ok()?;

    header.get("kid").filter(|kid| !kid.is_null()).map(display)
}

/// PHP's non-strict `base64_decode`: characters outside the alphabet skipped, a dangling
/// character dropped.
fn php_base64_decode(input: &str) -> Vec<u8> {
    let mut filtered: String = input
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '+' | '/'))
        .collect();

    if filtered.len() % 4 == 1 {
        filtered.pop();
    }

    let engine = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(DecodePaddingMode::RequireNone),
    );

    engine.decode(filtered).unwrap_or_default()
}

/// `hash_hmac('sha256', $data, $key)`.
fn hmac_sha256_hex(data: &str, key: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes());

    ring::hmac::sign(&key, data.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// `json_decode($body, true)`: `null` for a body that isn't JSON.
pub(super) fn json_decode(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or(Value::Null)
}

/// `http_build_query($fields, '', '&', PHP_QUERY_RFC1738)`: `null` fields left out.
pub(super) fn build_query(fields: &[(&str, Option<&str>)]) -> String {
    fields
        .iter()
        .filter_map(|(name, value)| value.map(|value| format!("{}={}", urlencode(name), urlencode(value))))
        .collect::<Vec<_>>()
        .join("&")
}
