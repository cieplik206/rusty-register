//! `Webkul\Shop\Http\Controllers\Customer\SessionController`: customers signing in and out.

use crate::support::views::composed as view;
use laravel::cookie::Cookie;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit, TooManyAttempts};
use laravel::validation::InvalidInput;
use serde_json::Value;

use super::super::input;
use crate::customer::captcha::Captcha;
use crate::http::auth::customer as auth;
use crate::http::cart;
use crate::http::middleware::shop::sign_in_for_request;
use crate::http::validation::validate_with_messages;
use crate::models::customer::Customer;
use crate::support::core::{self, config::display};
use crate::support::routes;
use crate::support::translator::trans;

/// `ThrottlesLogins`: six failed attempts a minute per email address and caller.
const MAX_ATTEMPTS: u32 = 6;

/// `shop.customer.session.index`.
pub async fn index(session: Session) -> laravel::Result<Response> {
    if auth::check(&session).await? {
        return Ok(routes::redirect("shop.home.index")?.into_response());
    }

    Ok(view("shop.customers.sign-in", ()).into_response())
}

/// `LoginRequest`: an email and a password of six characters, and the captcha while it is on.
pub async fn validate_login(input: &Value) -> laravel::Result<()> {
    let captcha = Captcha::new();
    let rules = captcha.validations(
        [
            ("email".to_owned(), "required|email".to_owned()),
            ("password".to_owned(), "required|min:6".to_owned()),
        ]
        .into(),
    );
    let messages = captcha.validation_messages(Default::default());

    let rules: Vec<(&str, &str)> = rules
        .iter()
        .map(|(attribute, rule)| (attribute.as_str(), rule.as_str()))
        .collect();
    let messages: Vec<(&str, String)> = messages
        .iter()
        .map(|(key, message)| (key.as_str(), message.clone()))
        .collect();

    validate_with_messages(input, &rules, &messages).await
}

/// `ThrottlesLogins::throttleKey`: the email address, lowercased, and the caller's address.
pub fn throttle_key(input: &Value, ip: &str) -> String {
    format!("{}|{ip}", display(&input["email"]).to_lowercase())
}

/// `ThrottlesLogins::sendLockoutResponse`'s errors: `auth.throttle` against the email.
pub fn lockout_errors(message: String) -> InvalidInput {
    let mut errors = InvalidInput::new();
    errors.add("email", message);
    errors
}

/// `trans('auth.throttle')` for the time left.
pub fn lockout_message(too_many: &TooManyAttempts) -> String {
    let seconds = too_many.retry_after().as_secs().max(1);
    let minutes = seconds.div_ceil(60);

    trans(
        "auth.throttle",
        &[("seconds", &seconds.to_string()), ("minutes", &minutes.to_string())],
    )
}

/// How signing in went, for the form and the API to answer in their own way.
pub enum SignIn {
    TooManyAttempts(String),
    InvalidCredentials,
    NotActivated,
    NotVerified,
    SignedIn(Box<Customer>),
}

/// The shared steps of `SessionController::store` and `API\CustomerController::login`: the
/// throttle, the credentials of the current channel, and the account's status; a customer who
/// signs in has their guest cart merged (`customer.after.login`).
pub async fn sign_in(session: &Session, input: &Value, ip: &str) -> laravel::Result<SignIn> {
    let limit = Limit::per_minute(MAX_ATTEMPTS);
    let key = throttle_key(input, ip);

    if let Err(too_many) = rate_limit::check(&key, limit).await? {
        return Ok(SignIn::TooManyAttempts(lockout_message(&too_many)));
    }

    let channel_id = core::current().current_channel().map(|channel| channel.id);

    let Some(customer) = auth::attempt(
        session,
        &display(&input["email"]),
        &display(&input["password"]),
        channel_id,
    )
    .await?
    else {
        rate_limit::hit(&key, limit).await?;
        return Ok(SignIn::InvalidCredentials);
    };

    rate_limit::clear(&key).await?;

    if customer.status == 0 {
        auth::logout(session);
        return Ok(SignIn::NotActivated);
    }

    if !customer.is_verified {
        auth::logout(session);
        return Ok(SignIn::NotVerified);
    }

    sign_in_for_request(Some(customer.clone())).await;
    cart::cart().await.merge_cart(&customer).await?;
    cart::reset_for(session, Some(customer.clone())).await;

    Ok(SignIn::SignedIn(Box::new(customer)))
}

/// The `enable-resend` and `email-for-resend` cookies the sign-in page offers a new verification
/// mail with, for a minute.
pub fn resend_cookies(response: Response, email: &str) -> Response {
    response
        .with_cookie(Cookie::new("enable-resend", "true").max_age(60.seconds()))
        .with_cookie(Cookie::new("email-for-resend", email.to_owned()).max_age(60.seconds()))
}

/// `shop.customer.session.create`.
pub async fn store(session: Session, request: Request) -> laravel::Result<Response> {
    let input = input();

    validate_login(&input).await?;

    let ip = request.ip().to_string();

    match sign_in(&session, &input, &ip).await? {
        SignIn::TooManyAttempts(too_many) => Ok(Redirect::back().with_errors(lockout_errors(too_many)).into_response()),
        SignIn::InvalidCredentials => {
            session.flash(
                "error",
                trans("shop::app.customers.login-form.invalid-credentials", &[]),
            );
            Ok(Redirect::back().into_response())
        }
        SignIn::NotActivated => {
            session.flash("warning", trans("shop::app.customers.login-form.not-activated", &[]));
            Ok(Redirect::back().into_response())
        }
        SignIn::NotVerified => {
            session.flash("info", trans("shop::app.customers.login-form.verify-first", &[]));
            Ok(resend_cookies(
                Redirect::back().into_response(),
                &display(&input["email"]),
            ))
        }
        SignIn::SignedIn(_) => {
            if let Some(intended) = session.pull::<String>("shop.url.intended") {
                return Ok(Redirect::to(intended).into_response());
            }

            let core = core::load().await?;
            if display(&core.config_data("customer.settings.login_options.redirected_to_page")) == "account" {
                return Ok(routes::redirect("shop.customers.account.profile.index")?.into_response());
            }

            Ok(routes::redirect("shop.home.index")?.into_response())
        }
    }
}

/// `shop.customer.session.destroy`.
pub async fn destroy(session: Session) -> laravel::Result<Redirect> {
    auth::logout(&session);
    sign_in_for_request(None).await;

    session.invalidate()?;

    // The invalidated session no longer points at a cart: the guest starts with none.
    cart::install(&session, None).await;

    routes::redirect("shop.home.index")
}
