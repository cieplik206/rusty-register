//! Ports of `Webkul\Core\Helpers\RevokedSessions`, `Webkul\Core\Helpers\SessionPurger` and
//! `Webkul\Core\Http\Middleware\PreventSessionRevival`: a session logged out (or dropped by a
//! password reset) is remembered, so a late write of it can never sign anyone back in.

use laravel::cache;
use laravel::config::session::Driver;
use laravel::db::{self, col};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use sha1::{Digest, Sha1};

/// The prefix Laravel gives every session key holding a signed in guard.
pub const GUARD_PREFIX: &str = "login_";

/// `RevokedSessions::CACHE_PREFIX`.
const REVOKED_PREFIX: &str = "revoked-session:";

/// The class whose name, hashed, Laravel puts in a guard's session key.
const SESSION_GUARD_CLASS: &str = "Illuminate\\Auth\\SessionGuard";

/// `RevokedSessions::revoke($identifier)`: remember the identifier for as long as its session
/// could have lived.
pub async fn revoke(identifier: &str) -> laravel::Result<()> {
    let lifetime = laravel::config().session.lifetime;

    cache::put(&revoked_key(identifier), true, lifetime).await
}

/// `RevokedSessions::has($identifier)`: whether the identifier names a session already taken away.
pub async fn is_revoked(identifier: &str) -> laravel::Result<bool> {
    cache::has(&revoked_key(identifier)).await
}

/// `SessionPurger::forget($guard, $userId)`: drop every stored session the guard holds for the
/// user, on the database driver alone, revoking all of them but `current`, the session the reset is
/// made from.
pub async fn forget(guard: &str, user_id: u64, current: Option<&str>) -> laravel::Result<()> {
    let config = laravel::config();
    if config.session.driver != Driver::Database {
        return Ok(());
    }

    let key = format!("{GUARD_PREFIX}{guard}_{}", sha1_hex(SESSION_GUARD_CLASS));

    if let Err(error) = purge(&config.session.table, &key, user_id, current).await {
        tracing::error!("{error}");
    }

    Ok(())
}

async fn purge(table: &str, key: &str, user_id: u64, current: Option<&str>) -> laravel::Result<()> {
    let identifiers: Vec<String> = db::table(table)
        .select(["id", "payload"])
        .order_by(col("id"))
        .get::<(String, String)>()
        .await?
        .into_iter()
        .filter(|(_, payload)| belongs_to(payload, key, user_id))
        .map(|(id, _)| id)
        .collect();

    db::table(table)
        .filter(col("id").is_in(identifiers.clone()))
        .delete()
        .await?;

    for identifier in identifiers {
        if Some(identifier.as_str()) != current {
            revoke(&identifier).await?;
        }
    }

    Ok(())
}

/// `belongsTo($payload, $key, $userId)`: whether the stored session signs the user in under the
/// guard's key. The payload is the attributes as JSON, encrypted when sessions are.
fn belongs_to(payload: &str, key: &str, user_id: u64) -> bool {
    let payload = if laravel::config().session.encrypt {
        match laravel::crypt::decrypt_string(payload) {
            Ok(payload) => payload,
            Err(_) => return false,
        }
    } else {
        payload.to_owned()
    };

    let Ok(Value::Object(session)) = serde_json::from_str::<Value>(&payload) else {
        return false;
    };

    session
        .get(key)
        .is_some_and(|value| php_int(value) == i128::from(user_id))
}

/// A started session as `PreventSessionRevival` sees it: its identifier and attributes.
#[derive(Debug, Clone, Default)]
pub struct SessionState {
    pub id: String,
    pub attributes: Map<String, Value>,
}

impl SessionState {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            attributes: Map::new(),
        }
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.attributes
            .get(key)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
    }

    pub fn put(&mut self, key: &str, value: impl Serialize) {
        self.attributes
            .insert(key.to_owned(), serde_json::to_value(value).unwrap_or(Value::Null));
    }

    pub fn forget(&mut self, key: &str) {
        self.attributes.remove(key);
    }

    /// `Store::invalidate()`: drop every attribute and move on to a new identifier.
    pub fn invalidate(&mut self) {
        self.attributes.clear();
        self.id = laravel::str::random(40);
    }

    /// `isAuthenticated($session)`: whether any guard has signed in on the session.
    fn is_authenticated(&self) -> bool {
        self.attributes.keys().any(|key| key.starts_with(GUARD_PREFIX))
    }
}

/// `PreventSessionRevival::handle($request, $next)`: remember a session logged out during the
/// request, and turn away one a late write brought back. A request without a session (`None`)
/// passes straight through.
pub async fn prevent_revival<R>(
    session: Option<&mut SessionState>,
    next: impl FnOnce(Option<&mut SessionState>) -> R,
) -> laravel::Result<R> {
    let Some(session) = session else {
        return Ok(next(None));
    };

    let identifier = session.id.clone();

    let mut authenticated = session.is_authenticated();

    if authenticated && is_revoked(&identifier).await? {
        session.invalidate();

        authenticated = false;
    }

    let response = next(Some(&mut *session));

    if authenticated && !session.is_authenticated() {
        revoke(&identifier).await?;
    }

    Ok(response)
}

fn revoked_key(identifier: &str) -> String {
    format!("{REVOKED_PREFIX}{}", sha1_hex(identifier))
}

/// PHP's `sha1($value)`.
fn sha1_hex(value: &str) -> String {
    Sha1::digest(value.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// PHP's `(int)` of a session value.
fn php_int(value: &Value) -> i128 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from))
            .unwrap_or_else(|| number.as_f64().unwrap_or_default() as i128),
        Value::String(text) => {
            let digits: String = text.trim_start().chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        }
        Value::Bool(flag) => i128::from(*flag),
        _ => 0,
    }
}
