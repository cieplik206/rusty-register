//! Port of `Installer/tests/Feature/InstallerSecurityTest.php`.
//!
//! Pest's `post($uri, $data)` sends `$data` as form fields, which `form_fields` encodes the way
//! Laravel's test client does. `assertForbidden()` is a 403 status. `base_path('.env')` is the
//! `.env` at the crate root; it is read as an optional file, so "unchanged" also covers the
//! installer not creating one.

use app::support::translator::trans;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{form_fields, route};

/// The `.env` at the application's base path, if there is one.
fn env_file() -> Option<Vec<u8>> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env")).ok()
}

/// `post($uri, $data)`.
async fn post(app: &Application, uri: &str, data: Value) -> TestResponse {
    app.post(uri).form(form_fields(data)).await
}

/// `post($uri, $data, ['X-Requested-With' => 'XMLHttpRequest'])`.
async fn post_ajax(app: &Application, uri: &str, data: Value) -> TestResponse {
    app.post(uri)
        .header("X-Requested-With", "XMLHttpRequest")
        .form(form_fields(data))
        .await
}

fn migration_parameters() -> Value {
    json!({
        "db_hostname": "localhost",
        "db_port": "3306",
        "db_name": "test_db",
        "db_username": "root",
        "db_password": "",
    })
}

fn seeder_parameters() -> Value {
    json!({
        "selectedParameters": {
            "allowed_locales": ["en"],
            "allowed_currencies": ["USD"],
        },
        "allParameters": {
            "app_locale": "en",
            "app_currency": "USD",
        },
    })
}

fn admin_parameters() -> Value {
    json!({
        "admin": "Admin User",
        "email": "admin@example.com",
        "password": "admin123",
    })
}

fn sample_product_parameters() -> Value {
    json!({
        "selectedLocales": ["en"],
        "selectedCurrencies": ["USD"],
    })
}

fn already_installed() -> Value {
    json!({ "message": trans("installer::app.installer.middleware.already-installed", &[]) })
}

// ============================================================================
// Browser Requests
// ============================================================================

#[laravel::test]
async fn should_block_access_to_installer_index_page_when_application_is_already_installed(app: Application) {
    app.get(route("installer.index"))
        .await
        .assert_redirect_to(route("shop.home.index"));
}

#[laravel::test]
async fn should_block_access_to_run_migration_endpoint_when_application_is_already_installed(app: Application) {
    post(&app, &route("installer.run_migration"), migration_parameters())
        .await
        .assert_redirect_to(route("shop.home.index"));
}

#[laravel::test]
async fn should_block_access_to_run_seeder_endpoint_when_application_is_already_installed(app: Application) {
    post(&app, &route("installer.run_seeder"), seeder_parameters())
        .await
        .assert_redirect_to(route("shop.home.index"));
}

#[laravel::test]
async fn should_block_access_to_create_admin_user_endpoint_when_application_is_already_installed(app: Application) {
    post(&app, &route("installer.create_admin_user"), admin_parameters())
        .await
        .assert_redirect_to(route("shop.home.index"));
}

#[laravel::test]
async fn should_block_access_to_seed_sample_products_endpoint_when_application_is_already_installed(app: Application) {
    post(
        &app,
        &route("installer.seed_sample_products"),
        sample_product_parameters(),
    )
    .await
    .assert_redirect_to(route("shop.home.index"));
}

// ============================================================================
// Ajax Requests
// ============================================================================

#[laravel::test]
async fn should_return_403_for_ajax_request_to_run_migration_endpoint_when_already_installed(app: Application) {
    post_ajax(&app, &route("installer.run_migration"), migration_parameters())
        .await
        .assert_status(403)
        .assert_json(already_installed());
}

#[laravel::test]
async fn should_return_403_for_ajax_request_to_run_seeder_endpoint_when_already_installed(app: Application) {
    post_ajax(&app, &route("installer.run_seeder"), seeder_parameters())
        .await
        .assert_status(403)
        .assert_json(already_installed());
}

#[laravel::test]
async fn should_return_403_for_ajax_request_to_create_admin_user_endpoint_when_already_installed(app: Application) {
    post_ajax(&app, &route("installer.create_admin_user"), admin_parameters())
        .await
        .assert_status(403)
        .assert_json(already_installed());
}

#[laravel::test]
async fn should_return_403_for_ajax_request_to_seed_sample_products_endpoint_when_already_installed(app: Application) {
    post_ajax(
        &app,
        &route("installer.seed_sample_products"),
        sample_product_parameters(),
    )
    .await
    .assert_status(403)
    .assert_json(already_installed());
}

// ============================================================================
// Percent-Encoded Paths
// ============================================================================

#[laravel::test]
async fn should_block_the_installer_index_when_it_is_reached_through_a_percent_encoded_path(app: Application) {
    app.get("/%69nstall").await.assert_redirect_to(route("shop.home.index"));
}

#[laravel::test]
async fn should_block_the_run_migration_endpoint_when_it_is_reached_through_a_percent_encoded_path(app: Application) {
    post(
        &app,
        "/%69nstall/api/run-migration",
        json!({
            "app_name": "Bagisto",
            "db_hostname": "127.0.0.2",
            "db_port": "3306",
            "db_name": "test_db",
            "db_username": "root",
            "db_password": "",
        }),
    )
    .await
    .assert_redirect_to(route("shop.home.index"));
}

#[laravel::test]
async fn should_return_403_for_an_ajax_request_to_the_run_migration_endpoint_reached_through_a_percent_encoded_path(
    app: Application,
) {
    post_ajax(&app, "/%69nstall/api/run-migration", json!({ "app_name": "Bagisto" }))
        .await
        .assert_status(403);
}

#[laravel::test]
async fn should_not_leave_the_env_writable_to_a_request_that_reaches_the_installer_through_a_percent_encoded_path(
    app: Application,
) {
    let before = env_file();

    let env_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");

    let _response = post(
        &app,
        "/%69nstall/api/run-migration",
        json!({ "app_name": format!("Bagisto\nAPP_CONFIG_CACHE={}", env_path.display()) }),
    )
    .await;

    assert_eq!(env_file(), before);
}
