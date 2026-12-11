//! Port of `Core/tests/Unit/AdminRequestTest.php`.

use app::config::bagisto::Bagisto;
use app::support::core::{is_admin_request, maintenance};
use laravel::axum::body::Body;
use laravel::http::Request;
use laravel::testing::prelude::*;

/// `Request::create($uri)`.
fn request(uri: &str) -> Request {
    Request::from_http(
        laravel::axum::http::Request::builder()
            .uri(uri)
            .body(Body::empty())
            .expect("the request is valid"),
    )
}

/// An application whose `app.admin_url` is set, as `config(['app.admin_url' => ...])` sets it.
macro_rules! with_admin_url {
    ($name:ident, $admin_url:expr) => {
        fn $name() -> Application {
            app::testing::configure()
                .with_config(|config, _| {
                    config.section_mut::<Bagisto>().admin_url = $admin_url.to_owned();
                })
                .create()
        }
    };
}

with_admin_url!(admin_url_admin, "admin");
with_admin_url!(admin_url_backend_with_slashes, "/backend/");
// PHP's `null` admin url reads as an empty string.
with_admin_url!(admin_url_unset, "");
with_admin_url!(admin_url_empty, "");
with_admin_url!(admin_url_only_a_slash, "/");

// ============================================================================
// Admin Requests
// ============================================================================

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_admin_root() {
    assert!(is_admin_request(&request("/admin")));
}

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_admin_page() {
    assert!(is_admin_request(&request("/admin/catalog/products")));
}

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_encoded_admin_page() {
    assert!(is_admin_request(&request("/%61dmin/dashboard")));
}

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_storefront_home_page() {
    assert!(!is_admin_request(&request("/")));
}

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_storefront_page_whose_qu_15a7ee2a()
 {
    assert!(!is_admin_request(&request("/search?query=admin/x")));
}

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_cached_image_whose_path_82a9d1eb()
 {
    assert!(!is_admin_request(&request("/cache/large/products/admin/x.png")));
}

#[laravel::test(app = admin_url_admin)]
async fn should_take_a_request_for_the_admin_panel_by_the_leading_segment_of_its_path__dataset_path_that_only_begins_wi_b08cb4eb()
 {
    assert!(!is_admin_request(&request("/administrator")));
}

#[laravel::test(app = admin_url_backend_with_slashes)]
async fn should_read_the_admin_url_without_its_slashes() {
    assert!(is_admin_request(&request("/backend/dashboard")));
    assert!(!is_admin_request(&request("/admin/dashboard")));
}

#[laravel::test(app = admin_url_unset)]
async fn should_take_no_request_for_the_admin_panel_when_no_admin_url_is_set__dataset_unset() {
    assert!(!is_admin_request(&request("/")));
}

#[laravel::test(app = admin_url_empty)]
async fn should_take_no_request_for_the_admin_panel_when_no_admin_url_is_set__dataset_empty() {
    assert!(!is_admin_request(&request("/")));
}

#[laravel::test(app = admin_url_only_a_slash)]
async fn should_take_no_request_for_the_admin_panel_when_no_admin_url_is_set__dataset_only_a_slash() {
    assert!(!is_admin_request(&request("/")));
}

// ============================================================================
// Maintenance Mode
// ============================================================================

// Laravel's own `PreventRequestsDuringMaintenance` excludes no path, so the paths maintenance mode
// lets through are the admin paths alone.

#[laravel::test(app = admin_url_admin)]
async fn should_let_the_admin_url_and_every_path_under_it_through_maintenance_as_down_writes_them_into_the_down_file__d_2656b98d()
 {
    assert_eq!(
        maintenance::excluded_paths(),
        vec!["admin".to_owned(), "admin/*".to_owned()]
    );
}

#[laravel::test(app = admin_url_backend_with_slashes)]
async fn should_let_the_admin_url_and_every_path_under_it_through_maintenance_as_down_writes_them_into_the_down_file__d_79494fd2()
 {
    assert_eq!(
        maintenance::excluded_paths(),
        vec!["backend".to_owned(), "backend/*".to_owned()]
    );
}

#[laravel::test(app = admin_url_empty)]
async fn should_let_the_admin_url_and_every_path_under_it_through_maintenance_as_down_writes_them_into_the_down_file__d_d406111a()
 {
    assert_eq!(maintenance::excluded_paths(), Vec::<String>::new());
}
