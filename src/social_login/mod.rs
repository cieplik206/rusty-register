//! Bagisto's `Webkul\SocialLogin` package: signing customers in through OAuth providers, with
//! Laravel Socialite.

mod accounts;
mod jwt;
mod oauth_one;
mod oauth_two;

use std::sync::Once;

use laravel::container::singleton;
use laravel::session::Session;
use serde_json::Value;

pub use accounts::{find_or_create_customer, first_last_name};

use crate::support::core::{self, config};
use crate::support::routes;
use crate::support::theme::{self, RenderTemplate};

/// Port of `Webkul\SocialLogin\Http\Controllers\LoginController::PROVIDERS`: each provider the
/// store may enable, with the `customer.settings.social_login` field enabling it.
pub const PROVIDERS: [(&str, &str); 5] = [
    ("facebook", "enable_facebook"),
    ("twitter", "enable_twitter"),
    ("google", "enable_google"),
    ("linkedin-openid", "enable_linkedin"),
    ("github", "enable_github"),
];

/// The identity a provider returns for the visitor (`Laravel\Socialite\Two\User`).
#[derive(Clone, Debug, Default)]
pub struct SocialUser {
    pub id: String,
    pub name: String,
    pub email: String,
}

/// Port of the `Socialite` facade: resolves the visitor's identity from a provider's OAuth
/// callback. [`Socialite::fake`] identifies every visitor as the given user, as
/// `Socialite::shouldReceive('driver->user')` does.
pub struct Socialite {
    fake: Option<SocialUser>,
}

impl Socialite {
    /// A Socialite whose every driver identifies the visitor as `user`.
    pub fn fake(user: SocialUser) -> Self {
        Self { fake: Some(user) }
    }

    /// Port of `Socialite::driver($provider)->redirect()`: the provider's authorization address
    /// the visitor is sent to, with what the callback checks kept in the session.
    pub async fn redirect(&self, provider: &str, session: &Session) -> laravel::Result<String> {
        match driver(provider).await? {
            Driver::OAuthTwo(provider) => Ok(provider.redirect(session)),
            Driver::Twitter(server) => server.redirect(session).await,
        }
    }

    /// Port of `Socialite::driver($provider)->user()`: the identity the provider's callback
    /// carries, `input` being the callback's query.
    pub async fn user(&self, provider: &str, session: &Session, input: &Value) -> laravel::Result<SocialUser> {
        if let Some(user) = &self.fake {
            return Ok(user.clone());
        }

        match driver(provider).await? {
            Driver::OAuthTwo(provider) => provider.user(session, input).await,
            Driver::Twitter(server) => server.user(session, input).await,
        }
    }
}

/// The Socialite the social login callback asks.
#[singleton]
async fn socialite() -> laravel::Result<Socialite> {
    Ok(Socialite { fake: None })
}

/// A Socialite driver as `Webkul\SocialLogin\SocialiteManager` creates it.
enum Driver {
    OAuthTwo(oauth_two::Provider),
    Twitter(oauth_one::Twitter),
}

/// The credentials a driver is configured with: `client_id`, `client_secret` and `redirect`.
struct Credentials {
    client_id: Option<String>,
    client_secret: Option<String>,
    redirect: String,
}

/// Port of `Manager::driver($driver)` over `Webkul\SocialLogin\SocialiteManager`'s
/// `create{Provider}Driver` methods.
async fn driver(provider: &str) -> laravel::Result<Driver> {
    let driver = match provider {
        "facebook" => Driver::OAuthTwo(oauth_two::Provider::new(
            oauth_two::Kind::Facebook,
            credentials("facebook", "facebook").await?,
        )),
        "google" => Driver::OAuthTwo(oauth_two::Provider::new(
            oauth_two::Kind::Google,
            credentials("google", "google").await?,
        )),
        "github" => Driver::OAuthTwo(oauth_two::Provider::new(
            oauth_two::Kind::GitHub,
            credentials("github", "github").await?,
        )),
        "linkedin-openid" => Driver::OAuthTwo(oauth_two::Provider::new(
            oauth_two::Kind::LinkedInOpenId,
            credentials("linkedin-openid", "linkedin").await?,
        )),
        // `createTwitterDriver`: the store's credentials carry no `oauth` key, so Twitter is
        // always the OAuth 1 server.
        "twitter" => Driver::Twitter(oauth_one::Twitter::new(credentials("twitter", "twitter").await?)?),
        other => {
            return Err(laravel::Error::msg(format!("Driver [{other}] not supported.")));
        }
    };

    Ok(driver)
}

/// The `{field}_client_id`, `{field}_client_secret` and `{field}_callback_url` settings of the
/// provider, the callback defaulting to the `customer.social_login.callback` route
/// (`SocialiteManager::create{Provider}Driver` and `SocialiteManager::formatRedirectUrl`).
async fn credentials(provider: &str, field: &str) -> laravel::Result<Credentials> {
    let core = core::load().await?;

    let setting = |name: &str| -> Option<String> {
        match core.config_data(&format!("customer.settings.social_login.{field}_{name}")) {
            Value::Null => None,
            value => Some(config::display(&value)),
        }
    };

    let callback_url = setting("callback_url");

    let redirect = match callback_url.filter(|url| config::is_truthy(&Value::String(url.clone()))) {
        Some(url) => url,
        None => routes::url("customer.social_login.callback", vec![provider.into()])?,
    };

    let redirect = if redirect.starts_with('/') {
        laravel::url::to(&redirect)
    } else {
        redirect
    };

    Ok(Credentials {
        client_id: setting("client_id"),
        client_secret: setting("client_secret"),
        redirect,
    })
}

/// Port of `Webkul\SocialLogin\Providers\EventServiceProvider::boot`: the provider links under
/// the sign-in and sign-up forms.
pub fn boot() {
    static LISTENING: Once = Once::new();

    LISTENING.call_once(|| {
        theme::listen_render("bagisto.shop.customers.login_form_controls.after", |_| {
            vec![RenderTemplate::View(
                "social_login::shop.customers.session.social-links".to_owned(),
            )]
        });
    });
}

/// `Str::random($length)`.
fn random(length: usize) -> String {
    laravel::str::random(length)
}
