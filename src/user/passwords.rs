//! Port of the `admins` password broker (`Password::broker('admins')`): Laravel's
//! `PasswordBroker` over a `DatabaseTokenRepository` on `admin_password_resets`, with
//! `config/auth.php`'s `expire` and `throttle` of 60 minutes and 60 seconds.

use hmac::{Hmac, KeyInit, Mac};
use laravel::db::{self, Values, col};
use laravel::hash;
use laravel::notification;
use laravel::time::{Timestamp, ToSpan};
use sha2::Sha256;

use crate::admin::mail::ResetPasswordNotification;
use crate::models::user::Admin;

const TABLE: &str = "admin_password_resets";

/// `'expire' => 60`, in seconds.
const EXPIRES: i64 = 60 * 60;

/// `'throttle' => 60`, in seconds.
const THROTTLE: i64 = 60;

/// The `PasswordBroker` constants a broker call answers with, under their translation keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// `RESET_LINK_SENT`.
    ResetLinkSent,
    /// `PASSWORD_RESET`.
    PasswordReset,
    /// `INVALID_USER`.
    InvalidUser,
    /// `INVALID_TOKEN`.
    InvalidToken,
    /// `RESET_THROTTLED`.
    ResetThrottled,
}

impl Status {
    /// The translation key PHP's constant holds.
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

/// `PasswordBroker::sendResetLink(['email' => $email])`: a new token for the admin with this
/// email, mailed to them as a `ResetPasswordNotification`.
pub async fn send_reset_link(email: &str) -> laravel::Result<Status> {
    let Some(admin) = Admin::first_where(Admin::email.eq(email)).await? else {
        return Ok(Status::InvalidUser);
    };

    if recently_created_token(&admin).await? {
        return Ok(Status::ResetThrottled);
    }

    let token = create_token(&admin).await?;

    notification::to(&admin)
        .send(ResetPasswordNotification { token })
        .await?;

    Ok(Status::ResetLinkSent)
}

/// `PasswordBroker::reset($credentials, $callback)`: the admin whose token this is, once the token
/// is spent, or why the reset is refused.
pub async fn reset(email: &str, token: &str) -> laravel::Result<Result<Admin, Status>> {
    let Some(admin) = Admin::first_where(Admin::email.eq(email)).await? else {
        return Ok(Err(Status::InvalidUser));
    };

    if !token_exists(&admin, token).await? {
        return Ok(Err(Status::InvalidToken));
    }

    Ok(Ok(admin))
}

/// `DatabaseTokenRepository::delete($user)`, once the callback has stored the new password.
pub async fn delete_token(admin: &Admin) -> laravel::Result<()> {
    db::table(TABLE).filter(col("email").eq(&admin.email)).delete().await?;

    Ok(())
}

/// `DatabaseTokenRepository::create($user)`: replaces the admin's token with a new one, stored
/// hashed, and returns the plain token.
async fn create_token(admin: &Admin) -> laravel::Result<String> {
    delete_token(admin).await?;

    let token = new_token();

    db::table(TABLE)
        .insert(vec![
            Values::new()
                .set("email", admin.email.as_str())
                .set("token", hash::make(&token).await?.into_string())
                .set("created_at", laravel::now()),
        ])
        .await?;

    Ok(token)
}

/// `DatabaseTokenRepository::createNewToken()`: `hash_hmac('sha256', Str::random(40), $hashKey)`.
fn new_token() -> String {
    let key = laravel::config().app.key.clone().unwrap_or_default();

    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(laravel::str::random(40).as_bytes());

    hex::encode(mac.finalize().into_bytes())
}

/// The admin's stored token and when it was made.
async fn record(admin: &Admin) -> laravel::Result<Option<(String, Option<Timestamp>)>> {
    db::table(TABLE)
        .select(["token", "created_at"])
        .filter(col("email").eq(&admin.email))
        .first::<(String, Option<Timestamp>)>()
        .await
}

/// `DatabaseTokenRepository::exists($user, $token)`: an unexpired token matching the plain one.
async fn token_exists(admin: &Admin, token: &str) -> laravel::Result<bool> {
    let Some((stored, created_at)) = record(admin).await? else {
        return Ok(false);
    };

    let expired = created_at.is_none_or(|created_at| created_at + EXPIRES.seconds() < laravel::now().timestamp());

    Ok(!expired && hash::check(token, &stored).await)
}

/// `DatabaseTokenRepository::recentlyCreatedToken($user)`: a token made within the throttle.
async fn recently_created_token(admin: &Admin) -> laravel::Result<bool> {
    let Some((_, Some(created_at))) = record(admin).await? else {
        return Ok(false);
    };

    Ok(created_at + THROTTLE.seconds() > laravel::now().timestamp())
}
