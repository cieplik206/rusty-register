//! Port of `Core/tests/Unit/SessionPurgerTest.php`.
//!
//! `config(['session.driver' => ...])` is the test application's `SESSION_DRIVER`. A stored
//! session's payload is what Laravel for Rust's database driver writes: the attributes as JSON,
//! encrypted when `SESSION_ENCRYPT` is on. `session()->setId($current)` is the `current` session
//! `SessionPurger::forget` is given.

use app::support::core::sessions;
use laravel::cache;
use laravel::db::{self, col, values};
use laravel::testing::prelude::*;
use serde_json::json;

fn app_with_database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

fn app_with_file_sessions() -> Application {
    app::testing::configure().with_env("SESSION_DRIVER", "file").create()
}

/// `beforeEach`: a clean cache and an empty `sessions` table.
async fn before_each() -> laravel::Result<()> {
    cache::flush().await?;

    db::table("sessions").delete().await?;
    Ok(())
}

/// The session key Laravel writes when the given guard signs a user in.
fn purged_guard_key(guard: &str) -> String {
    format!("login_{guard}_59ba36addc2b2f9401580f014c7f58ea4e30989d")
}

/// Store a session row signing the given user in under that guard, and return its identifier.
/// Laravel fills the column from the default guard alone, so callers state what it holds.
async fn stored_session_for(
    label: &str,
    guard: &str,
    user_id: u64,
    column_user_id: Option<u64>,
) -> laravel::Result<String> {
    let identifier = format!("{label:x<40}");

    let payload = serde_json::to_string(&json!({ purged_guard_key(guard): user_id }))?;
    let payload = if laravel::config().session.encrypt {
        laravel::crypt::encrypt_string(&payload)?
    } else {
        payload
    };

    db::table("sessions")
        .insert(values! {
            id: identifier.clone(),
            user_id: column_user_id,
            ip_address: "127.0.0.1",
            user_agent: "probe",
            payload: payload,
            last_activity: laravel::now(),
        })
        .await?;

    Ok(identifier)
}

/// `DB::table('sessions')->whereIn('id', $identifiers)->count()`.
async fn stored_sessions(identifiers: &[&str]) -> laravel::Result<u64> {
    db::table("sessions")
        .filter(col("id").is_in(identifiers.to_vec()))
        .count()
        .await
}

// ============================================================================
// Revoking What It Drops
// ============================================================================

#[laravel::test(app = app_with_database_sessions)]
async fn should_revoke_every_session_it_drops_for_the_user() -> laravel::Result<()> {
    before_each().await?;

    let first = stored_session_for("phone", "customer", 42, Some(42)).await?;
    let second = stored_session_for("laptop", "customer", 42, Some(42)).await?;

    sessions::forget("customer", 42, None).await?;

    assert_eq!(stored_sessions(&[&first, &second]).await?, 0);
    assert!(sessions::is_revoked(&first).await?);
    assert!(sessions::is_revoked(&second).await?);
    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn should_not_revoke_the_session_the_reset_is_made_from() -> laravel::Result<()> {
    before_each().await?;

    let current = stored_session_for("current", "customer", 42, Some(42)).await?;
    let other = stored_session_for("other", "customer", 42, Some(42)).await?;

    sessions::forget("customer", 42, Some(&current)).await?;

    assert!(!sessions::is_revoked(&current).await?);
    assert!(sessions::is_revoked(&other).await?);
    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn should_drop_an_admin_session_whose_row_carries_no_user_id_of_its_own() -> laravel::Result<()> {
    before_each().await?;

    let elsewhere = stored_session_for("elsewhere", "admin", 42, None).await?;

    sessions::forget("admin", 42, None).await?;

    assert_eq!(stored_sessions(&[&elsewhere]).await?, 0);
    assert!(sessions::is_revoked(&elsewhere).await?);
    Ok(())
}

// ============================================================================
// Leaving Everything Else Alone
// ============================================================================

#[laravel::test(app = app_with_database_sessions)]
async fn should_leave_the_sessions_of_another_user_untouched() -> laravel::Result<()> {
    before_each().await?;

    let theirs = stored_session_for("theirs", "customer", 99, Some(99)).await?;

    sessions::forget("customer", 42, None).await?;

    assert_eq!(stored_sessions(&[&theirs]).await?, 1);
    assert!(!sessions::is_revoked(&theirs).await?);
    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn should_leave_a_session_signed_in_under_a_different_guard_untouched() -> laravel::Result<()> {
    before_each().await?;

    let admin = stored_session_for("admin", "admin", 42, None).await?;

    sessions::forget("customer", 42, None).await?;

    assert_eq!(stored_sessions(&[&admin]).await?, 1);
    assert!(!sessions::is_revoked(&admin).await?);
    Ok(())
}

#[laravel::test(app = app_with_file_sessions)]
async fn should_do_nothing_when_sessions_are_not_stored_in_the_database() -> laravel::Result<()> {
    before_each().await?;

    let stored = stored_session_for("filed", "customer", 42, Some(42)).await?;

    sessions::forget("customer", 42, None).await?;

    assert_eq!(stored_sessions(&[&stored]).await?, 1);
    assert!(!sessions::is_revoked(&stored).await?);
    Ok(())
}
