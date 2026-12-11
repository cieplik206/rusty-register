//! Port of `packages/Webkul/Shop/tests/Feature/MaintenanceModeTest.php`.

// Dataset rows are named `case__dataset_row`, as the coverage map reads them.
#![allow(non_snake_case)]

use app::models::category::{Category, CategoryTranslation};
use app::models::core::Channel;
use app::support::core::{self, config};
use app::support::maintenance;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The state `beforeEach` leaves: the channel under maintenance and the admin url.
struct Maintenance {
    channel: Channel,
    admin_url: String,
}

impl Maintenance {
    fn hostname(&self) -> String {
        self.channel.hostname.clone().unwrap_or_default()
    }
}

/// `maintenanceModeForThisTestOnly()`: the store put into maintenance mode in memory, rather than
/// in the file that the web server and every other test worker read.
async fn maintenance_mode_for_this_test_only() -> laravel::Result<()> {
    maintenance::use_driver("array");

    maintenance::activate(json!({})).await
}

/// `channelUnderMaintenance()`: a channel on its own host with its maintenance mode switched on.
async fn channel_under_maintenance() -> laravel::Result<Channel> {
    create!(Channel::factory() {
        hostname: "http://maintenance.test",
        is_maintenance_on: true,
    })
    .await
}

/// `beforeEach`.
async fn before_each() -> laravel::Result<Maintenance> {
    maintenance_mode_for_this_test_only().await?;

    let channel = channel_under_maintenance().await?;

    let admin_url = config::admin_url().trim_matches('/').to_owned();

    core::refresh().await?;

    Ok(Maintenance { channel, admin_url })
}

/// The test application with `config(['app.debug' => false])`.
fn app_without_debug() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

// Storefront

#[laravel::test]
async fn should_hold_back_the_storefront_while_its_channel_is_under_maintenance(
    app: Application,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    app.get(maintenance.hostname()).await.assert_status(503);
    Ok(())
}

#[laravel::test]
async fn should_hold_back_a_storefront_page_whose_path_only_begins_with_the_admin_url_letters(
    app: Application,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    app.get(format!("{}/{}-desk", maintenance.hostname(), maintenance.admin_url))
        .await
        .assert_status(503);
    Ok(())
}

// Maintenance Payload

#[laravel::test]
async fn should_let_a_visitor_holding_the_bypass_secret_through_and_remember_them(
    app: Application,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    maintenance::activate(json!({ "secret": "let-me-in" })).await?;

    app.get(format!("{}/let-me-in", maintenance.hostname()))
        .await
        .assert_redirect_to("/")
        .assert_cookie_present("laravel_maintenance");
    Ok(())
}

#[laravel::test]
async fn should_send_a_page_request_to_the_redirect_the_maintenance_names(app: Application) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    maintenance::activate(json!({ "redirect": "/" })).await?;

    app.get(format!("{}/contact-us", maintenance.hostname()))
        .await
        .assert_redirect_to("/");
    Ok(())
}

async fn should_answer_a_json_request_with_a_503_rather_than_the_redirect_or_page_a_browser_gets(
    app: Application,
    payload: Value,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    maintenance::activate(payload).await?;

    app.get(format!("{}/api/products", maintenance.hostname()))
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .await
        .assert_status(503)
        .assert_header("content-type", "application/json");
    Ok(())
}

#[laravel::test]
async fn should_answer_a_json_request_with_a_503_rather_than_the_redirect_or_page_a_browser_gets__dataset_redirect(
    app: Application,
) -> laravel::Result<()> {
    should_answer_a_json_request_with_a_503_rather_than_the_redirect_or_page_a_browser_gets(
        app,
        json!({ "redirect": "/" }),
    )
    .await
}

#[laravel::test]
async fn should_answer_a_json_request_with_a_503_rather_than_the_redirect_or_page_a_browser_gets__dataset_page(
    app: Application,
) -> laravel::Result<()> {
    should_answer_a_json_request_with_a_503_rather_than_the_redirect_or_page_a_browser_gets(
        app,
        json!({ "template": "<html>Back soon</html>" }),
    )
    .await
}

async fn should_tell_a_client_when_to_try_again_whether_it_asked_for_a_page_or_for_json(
    app: Application,
    json: bool,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    maintenance::activate(json!({ "retry": 60 })).await?;

    let url = format!("{}/contact-us", maintenance.hostname());

    let request = if json {
        app.get(url)
            .header("content-type", "application/json")
            .header("accept", "application/json")
    } else {
        app.get(url)
    };

    request.await.assert_status(503).assert_header("retry-after", "60");
    Ok(())
}

#[laravel::test(app = app_without_debug)]
async fn should_tell_a_client_when_to_try_again_whether_it_asked_for_a_page_or_for_json__dataset_page_request(
    app: Application,
) -> laravel::Result<()> {
    should_tell_a_client_when_to_try_again_whether_it_asked_for_a_page_or_for_json(app, false).await
}

#[laravel::test(app = app_without_debug)]
async fn should_tell_a_client_when_to_try_again_whether_it_asked_for_a_page_or_for_json__dataset_json_request(
    app: Application,
) -> laravel::Result<()> {
    should_tell_a_client_when_to_try_again_whether_it_asked_for_a_page_or_for_json(app, true).await
}

// Admin Panel

#[laravel::test]
async fn should_keep_the_admin_panel_open_while_the_channel_is_under_maintenance(
    app: Application,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    app.get(format!("{}/{}/login", maintenance.hostname(), maintenance.admin_url))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_answer_a_path_under_the_admin_url_that_no_admin_route_matches_as_not_found_rather_than_a_storefront_page(
    app: Application,
) -> laravel::Result<()> {
    let maintenance = before_each().await?;

    let category = Category::factory().has_translations().create().await?;
    let slug = CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category.id))
        .first_or_fail()
        .await?
        .slug;

    app.get(format!("{}/{}/{slug}", maintenance.hostname(), maintenance.admin_url))
        .await
        .assert_not_found();
    Ok(())
}
