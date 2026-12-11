//! Port of `packages/Webkul/Admin/tests/Feature/Configuration/CacheManagementTest.php`.

#![allow(non_snake_case)]

use app::admin::cache_manager::CacheManagerService;
use app::fpc::{self, PageRequest};
use app::support::translator::trans;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::fpc::FpcBench;
use crate::support::{admin_session, login_as_admin, route};

/// `cacheStorefrontPage()`: a rendered storefront page stored in a page cache of this test's own.
async fn cache_storefront_page() -> laravel::Result<PageRequest> {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();
    bench.cache_page("/", None, None).await
}

/// `postJson(route('admin.configuration.cache_management.execute'), ['action' => $action])` as
/// the signed-in admin.
async fn execute(app: &Application, action: &str) -> laravel::Result<TestResponse> {
    let admin = login_as_admin().await?;

    Ok(app
        .post(route("admin.configuration.cache_management.execute"))
        .with_session(admin_session(&admin))
        .json(json!({ "action": action }))
        .await)
}

/// Pest's `toContain` on the reported command: a substring of a string, an item of a list.
fn contains(command: &Value, needle: &str) -> bool {
    match command {
        Value::String(text) => text.contains(needle),
        Value::Array(items) => items.iter().any(|item| item == needle),
        _ => false,
    }
}

// Page Cache

#[laravel::test]
async fn should_flush_every_cached_storefront_page_from_the_full_page_cache_settings(
    app: Application,
) -> laravel::Result<()> {
    let request = cache_storefront_page().await?;

    assert!(fpc::has_been_cached(&request).await?);

    execute(&app, "clear-page-cache").await?.assert_ok();

    assert!(!fpc::has_been_cached(&request).await?);
    Ok(())
}

#[laravel::test]
async fn should_drop_the_page_cache_along_with_the_application_caches_when_clearing_everything(
    app: Application,
) -> laravel::Result<()> {
    let request = cache_storefront_page().await?;

    assert!(fpc::has_been_cached(&request).await?);

    let response = execute(&app, "clear-all").await?;
    response.assert_ok();

    assert!(!fpc::has_been_cached(&request).await?);
    let command = &response.json()["command"];
    assert!(
        contains(command, "responsecache:clear"),
        "the command {command} doesn't contain responsecache:clear"
    );
    Ok(())
}

// Messages

#[laravel::test]
async fn should_offer_every_action_a_sentence_of_its_own(_app: Application) -> laravel::Result<()> {
    let manager = CacheManagerService::default();

    let actions = manager
        .clear_actions()
        .iter()
        .chain(manager.build_actions())
        .chain(manager.page_actions())
        .map(|(action, _)| action);

    for action in actions {
        let key = format!("admin::app.configuration.index.cache-management.results.{action}");

        assert_ne!(trans(&key, &[]), key, "the {action} action has no sentence of its own");
    }
    Ok(())
}

async fn answers_a_cache_action_with_its_own_sentence(app: Application, action: &str) -> laravel::Result<()> {
    let response = execute(&app, action).await?;
    response.assert_ok();

    let message = response.json()["message"].clone();
    assert_eq!(
        message,
        json!(trans(
            &format!("admin::app.configuration.index.cache-management.results.{action}"),
            &[]
        ))
    );
    assert!(
        !message.as_str().unwrap_or_default().contains(':'),
        "the message {message} contains a colon"
    );
    Ok(())
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_all(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-all").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_config(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-config").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_cache(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-cache").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_compiled(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-compiled").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_events(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-events").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_routes(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-routes").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_views(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-views").await
}

#[laravel::test]
async fn should_answer_a_cache_action_with_its_own_sentence_rather_than_the_command_it_ran__clear_page_cache(
    app: Application,
) -> laravel::Result<()> {
    answers_a_cache_action_with_its_own_sentence(app, "clear-page-cache").await
}

#[laravel::test]
async fn should_fall_back_to_naming_an_action_the_way_its_button_does_when_it_has_no_sentence(
    app: Application,
) -> laravel::Result<()> {
    // The anonymous subclass overriding `$clearActions`.
    app.swap(CacheManagerService {
        clear_actions: vec![
            ("clear-views".into(), vec!["view:clear".into()]),
            ("clear-unnamed".into(), vec!["view:clear".into()]),
        ],
        ..Default::default()
    });

    let response = execute(&app, "clear-unnamed").await?;
    response.assert_ok();

    let message = response.json()["message"].clone();
    assert_eq!(
        message,
        json!(trans(
            "admin::app.configuration.index.cache-management.action-success",
            &[("action", "clear-unnamed")]
        ))
    );
    assert!(
        !message.as_str().unwrap_or_default().contains("view:clear"),
        "the message {message} names the command"
    );
    Ok(())
}

#[laravel::test]
async fn should_still_report_the_command_it_ran_which_the_cache_console_prints(
    app: Application,
) -> laravel::Result<()> {
    let response = execute(&app, "clear-views").await?;
    response.assert_ok();

    assert_eq!(response.json()["command"], json!("view:clear"));
    Ok(())
}

// Guards

#[laravel::test]
async fn should_refuse_a_cache_action_it_does_not_know(app: Application) -> laravel::Result<()> {
    execute(&app, "clear-everything-please")
        .await?
        .assert_unprocessable()
        .assert_json_path("success", false);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_no_action_is_named(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.configuration.cache_management.execute"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["action"]);
    Ok(())
}

#[laravel::test]
async fn should_deny_a_guest_the_cache_actions(app: Application) -> laravel::Result<()> {
    app.post(route("admin.configuration.cache_management.execute"))
        .json(json!({ "action": "clear-page-cache" }))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}
