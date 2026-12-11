//! Port of `Core/tests/Unit/PreventSessionRevivalTest.php`.
//!
//! The middleware's `handle($request, $next)` is `sessions::prevent_revival` over the request's
//! started session (`SessionState`, an identifier and its attributes, standing in for Laravel's
//! `Store`), or `None` for a request that carries no session.

use app::support::core::sessions::{self, SessionState};
use laravel::cache;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// A session key of the shape Laravel writes when a guard signs in.
fn revival_guard_key() -> &'static str {
    "login_admin_59ba36addc2b2f9401580f014c7f58ea4e30989d"
}

/// A label padded into the forty alphanumeric characters a session identifier has to be.
fn revivable_session_id(label: &str) -> String {
    format!("{label:x<40}")
}

/// A started session holding the given attributes under the identifier the label names.
fn revivable_session(label: &str, attributes: Value) -> SessionState {
    let mut store = SessionState::new(revivable_session_id(label));

    if let Value::Object(attributes) = attributes {
        for (key, value) in attributes {
            store.put(&key, value);
        }
    }

    store
}

/// Run one request through the middleware, optionally changing the session while it is inside.
async fn pass_through_revival_guard(
    mut session: SessionState,
    during: Option<fn(&mut SessionState)>,
) -> laravel::Result<SessionState> {
    sessions::prevent_revival(Some(&mut session), |session| {
        if let (Some(during), Some(session)) = (during, session) {
            during(session);
        }
    })
    .await?;

    Ok(session)
}

// ============================================================================
// Requests That Carry No Session
// ============================================================================

#[laravel::test]
async fn should_let_a_request_whose_route_starts_no_session_straight_through(_app: Application) -> laravel::Result<()> {
    cache::flush().await?;

    let (has_session, response) = sessions::prevent_revival(None, |session| (session.is_some(), "handled")).await?;

    assert!(!has_session);
    assert_eq!(response, "handled");
    Ok(())
}

// ============================================================================
// Turning Away A Revived Session
// ============================================================================

#[laravel::test]
async fn should_turn_away_a_session_written_back_after_it_was_logged_out(_app: Application) -> laravel::Result<()> {
    cache::flush().await?;

    pass_through_revival_guard(
        revivable_session("revived", json!({ revival_guard_key(): 1 })),
        Some(|session| session.forget(revival_guard_key())),
    )
    .await?;

    let revived =
        pass_through_revival_guard(revivable_session("revived", json!({ revival_guard_key(): 1 })), None).await?;

    assert_eq!(revived.get::<Value>(revival_guard_key()), None);
    assert_ne!(revived.id, revivable_session_id("revived"));
    Ok(())
}

// ============================================================================
// Leaving Every Other Session Alone
// ============================================================================

#[laravel::test]
async fn should_leave_a_session_it_never_logged_out_signed_in(_app: Application) -> laravel::Result<()> {
    cache::flush().await?;

    pass_through_revival_guard(revivable_session("steady", json!({ revival_guard_key(): 1 })), None).await?;

    let again =
        pass_through_revival_guard(revivable_session("steady", json!({ revival_guard_key(): 1 })), None).await?;

    assert_eq!(again.get::<Value>(revival_guard_key()), Some(json!(1)));
    assert_eq!(again.id, revivable_session_id("steady"));
    Ok(())
}

#[laravel::test]
async fn should_keep_a_guest_session_whose_identifier_a_logged_out_one_once_used(
    _app: Application,
) -> laravel::Result<()> {
    cache::flush().await?;

    pass_through_revival_guard(
        revivable_session("recycled", json!({ revival_guard_key(): 1 })),
        Some(|session| session.forget(revival_guard_key())),
    )
    .await?;

    let guest = pass_through_revival_guard(revivable_session("recycled", json!({ "cart_id": 7 })), None).await?;

    assert_eq!(guest.get::<Value>("cart_id"), Some(json!(7)));
    assert_eq!(guest.id, revivable_session_id("recycled"));
    Ok(())
}

#[laravel::test]
async fn should_not_revoke_a_session_that_signs_in_during_the_request(_app: Application) -> laravel::Result<()> {
    cache::flush().await?;

    pass_through_revival_guard(
        revivable_session("fresh", json!({})),
        Some(|session| session.put(revival_guard_key(), 1)),
    )
    .await?;

    let next = pass_through_revival_guard(revivable_session("fresh", json!({ revival_guard_key(): 1 })), None).await?;

    assert_eq!(next.get::<Value>(revival_guard_key()), Some(json!(1)));
    assert_eq!(next.id, revivable_session_id("fresh"));
    Ok(())
}
