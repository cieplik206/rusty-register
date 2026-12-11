//! Port of the `customers` password broker (`Password::broker('customers')`): Laravel's
//! `PasswordBroker` over a `DatabaseTokenRepository` on `customer_password_resets`, with the
//! `auth.passwords.customers` expiry of 60 minutes and throttle of 60 seconds.

use laravel::db::{self, col, values};
use laravel::model::update;
use laravel::notification;
use laravel::time::Timestamp;

use crate::models::customer::Customer;
use crate::shop::mail::customer::ResetPasswordNotification;

const TABLE: &str = "customer_password_resets";

/// `auth.passwords.customers.expire`, in seconds.
const EXPIRE: i64 = 60 * 60;

/// `auth.passwords.customers.throttle`, in seconds.
const THROTTLE: i64 = 60;

/// The broker's answers, as the `Password::*` constants name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    ResetLinkSent,
    PasswordReset,
    InvalidUser,
    InvalidToken,
    ResetThrottled,
}

impl Status {
    /// The constant's value: the translation key of its message.
    pub fn key(self) -> &'static str {
        match self {
            Self::ResetLinkSent => "passwords.sent",
            Self::PasswordReset => "passwords.reset",
            Self::InvalidUser => "passwords.user",
            Self::InvalidToken => "passwords.token",
            Self::ResetThrottled => "passwords.throttled",
        }
    }
}

#[derive(db::FromRow)]
struct ResetRow {
    token: String,
    created_at: Option<Timestamp>,
}

/// `retrieveByCredentials(['email' => .., 'channel_id' => ..])`: the customer of the channel.
pub async fn customer_of(email: &str, channel_id: u32) -> laravel::Result<Option<Customer>> {
    Customer::query()
        .filter(Customer::email.eq(Some(email.to_owned())))
        .filter(Customer::channel_id.eq(Some(channel_id)))
        .first()
        .await
}

/// `PasswordBroker::sendResetLink($credentials)`: a new token emailed to the channel's customer
/// with the address, unless one was issued within the throttle.
pub async fn send_reset_link(email: &str, channel_id: u32) -> laravel::Result<Status> {
    let Some(customer) = customer_of(email, channel_id).await? else {
        return Ok(Status::InvalidUser);
    };

    if recently_created_token(&customer).await? {
        return Ok(Status::ResetThrottled);
    }

    let token = create_token(&customer).await?;

    notification::to(&customer)
        .send(ResetPasswordNotification { token })
        .await?;

    Ok(Status::ResetLinkSent)
}

/// `PasswordBroker::reset($credentials, $callback)`: the customer's new password, when the token
/// is theirs and current. The token is spent.
pub async fn reset(
    email: &str,
    channel_id: u32,
    token: &str,
    password: &str,
    current_session: Option<&str>,
) -> laravel::Result<Status> {
    let Some(mut customer) = customer_of(email, channel_id).await? else {
        return Ok(Status::InvalidUser);
    };

    if !token_exists(&customer, token).await? {
        return Ok(Status::InvalidToken);
    }

    reset_password(&mut customer, password, current_session).await?;

    delete_tokens(&customer).await?;

    Ok(Status::PasswordReset)
}

/// `ResetPasswordController::resetPassword`: the new password and a new remember token; the
/// customer's other sessions end.
async fn reset_password(customer: &mut Customer, password: &str, current_session: Option<&str>) -> laravel::Result<()> {
    let password = laravel::hash::make(password).await?.into_string();

    update!(customer {
        password: Some(password),
        remember_token: Some(laravel::str::random(60)),
    })
    .await?;

    crate::support::core::sessions::forget("customer", u64::from(customer.id), current_session).await
}

/// Port of `DatabaseTokenRepository::create` for the `customers` broker: stores a hashed reset
/// token for the customer's email in `customer_password_resets` and returns the plain token.
pub async fn create_token(customer: &Customer) -> laravel::Result<String> {
    delete_tokens(customer).await?;

    let token = new_token();

    db::table(TABLE)
        .insert(values! {
            email: customer.email.clone(),
            token: laravel::hash::make(token.clone()).await?.into_string(),
            created_at: laravel::now(),
        })
        .await?;

    Ok(token)
}

/// `DatabaseTokenRepository::createNewToken`: `hash_hmac('sha256', Str::random(40), $key)`.
fn new_token() -> String {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes());
    let tag = ring::hmac::sign(&key, laravel::str::random(40).as_bytes());

    tag.as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

async fn record(customer: &Customer) -> laravel::Result<Option<ResetRow>> {
    db::table(TABLE)
        .select(["token", "created_at"])
        .filter(col("email").eq(customer.email.clone()))
        .first()
        .await
}

/// `DatabaseTokenRepository::exists`: a token for the customer, not expired, matching the hash.
async fn token_exists(customer: &Customer, token: &str) -> laravel::Result<bool> {
    let Some(record) = record(customer).await? else {
        return Ok(false);
    };

    if seconds_since(record.created_at) > EXPIRE {
        return Ok(false);
    }

    Ok(laravel::hash::check(token, record.token).await)
}

/// `DatabaseTokenRepository::recentlyCreatedToken`.
async fn recently_created_token(customer: &Customer) -> laravel::Result<bool> {
    Ok(record(customer)
        .await?
        .is_some_and(|record| seconds_since(record.created_at) < THROTTLE))
}

async fn delete_tokens(customer: &Customer) -> laravel::Result<()> {
    db::table(TABLE)
        .filter(col("email").eq(customer.email.clone()))
        .delete()
        .await?;

    Ok(())
}

/// Seconds since the token was created; a token without a time counts as long expired.
fn seconds_since(created_at: Option<Timestamp>) -> i64 {
    created_at.map_or(i64::MAX, |created_at| {
        laravel::now().timestamp().as_second() - created_at.as_second()
    })
}
