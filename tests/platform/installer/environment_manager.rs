//! Port of `Installer/tests/Feature/EnvironmentManagerTest.php`.
//!
//! PHP reaches the protected parser through reflection; in Rust it is a public function of the
//! installer's environment manager, called with the lines directly so the real `.env` is left alone.

use app::installer::environment_manager::{database_url, ensure_supported_database, resolve_env_variable};
use laravel::testing::prelude::*;

/// Read a value through the parser, leaving the real `.env` that parallel runs share alone.
fn resolve_env(lines: &[&str], key: &str, default: Option<&str>) -> Option<String> {
    resolve_env_variable(lines, key, default)
}

// ============================================================================
// Value Parsing
// ============================================================================

#[laravel::test]
async fn should_preserve_a_value_that_contains_an_equals_sign(_app: Application) {
    let lines = ["DB_PASSWORD=\"examplePassword=\""];

    assert_eq!(
        resolve_env(&lines, "DB_PASSWORD", None).as_deref(),
        Some("examplePassword=")
    );
}

#[laravel::test]
async fn should_preserve_a_value_that_contains_multiple_equals_signs(_app: Application) {
    let lines = ["TOKEN=abc=def=ghi"];

    assert_eq!(resolve_env(&lines, "TOKEN", None).as_deref(), Some("abc=def=ghi"));
}

#[laravel::test]
async fn should_preserve_spaces_inside_a_quoted_value(_app: Application) {
    let lines = ["APP_NAME=\"My Store\""];

    assert_eq!(resolve_env(&lines, "APP_NAME", None).as_deref(), Some("My Store"));
}

#[laravel::test]
async fn should_trim_whitespace_around_the_key_and_the_equals_sign(_app: Application) {
    let lines = ["DB_HOST = 127.0.0.1"];

    assert_eq!(resolve_env(&lines, "DB_HOST", None).as_deref(), Some("127.0.0.1"));
}

#[laravel::test]
async fn should_return_an_empty_string_for_a_key_with_no_value(_app: Application) {
    let lines = ["DB_PASSWORD="];

    assert_eq!(resolve_env(&lines, "DB_PASSWORD", None).as_deref(), Some(""));
}

#[laravel::test]
async fn should_skip_blank_lines_and_comments(_app: Application) {
    let lines = ["# DB_PASSWORD=commented", "", "DB_PASSWORD=realSecret"];

    assert_eq!(resolve_env(&lines, "DB_PASSWORD", None).as_deref(), Some("realSecret"));
}

#[laravel::test]
async fn should_match_the_key_exactly_and_not_by_substring(_app: Application) {
    let lines = ["APP_ENV=production", "APP_ENV_LABEL=staging"];

    assert_eq!(resolve_env(&lines, "APP_ENV_LABEL", None).as_deref(), Some("staging"));
}

#[laravel::test]
async fn should_return_the_default_when_the_key_is_not_present(_app: Application) {
    let lines = ["APP_ENV=production"];

    assert_eq!(
        resolve_env(&lines, "DB_PASSWORD", Some("fallback")).as_deref(),
        Some("fallback")
    );
}

// ============================================================================
// Supported Databases
// ============================================================================

#[laravel::test]
async fn should_accept_a_postgresql_database(_app: Application) {
    let url = database_url("pgsql", "127.0.0.1", "5432", "bagisto", "postgres", "");

    assert_eq!(url, "postgres://postgres@127.0.0.1:5432/bagisto");
    assert!(ensure_supported_database(&url).is_ok());
}

#[laravel::test]
async fn should_refuse_a_mysql_or_mariadb_database_before_migrating(_app: Application) {
    for connection in ["mysql", "mariadb"] {
        let url = database_url(connection, "127.0.0.1", "3306", "bagisto", "root", "");

        let error = ensure_supported_database(&url).expect_err(connection);

        assert_eq!(
            error.to_string(),
            format!("The {connection} database driver is not supported: Bagisto runs on PostgreSQL (pgsql) only.")
        );
    }
}
