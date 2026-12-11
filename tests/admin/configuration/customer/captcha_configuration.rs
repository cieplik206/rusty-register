//! Port of `packages/Webkul/Admin/tests/Feature/Configuration/Customer/CaptchaConfigurationTest.php`.

use app::models::core::{Channel, CoreConfig, Locale};
use app::support::core;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, assert_see_text, login_as_admin, route_with, set_config};

/// `route('admin.configuration.index', ['customer', 'captcha'])`.
fn captcha_page() -> String {
    route_with("admin.configuration.index", vec!["customer".into(), "captcha".into()])
}

/// `route('admin.configuration.store', ['customer', 'captcha'])`.
fn captcha_store() -> String {
    route_with("admin.configuration.store", vec!["customer".into(), "captcha".into()])
}

/// The request saving the captcha credentials for the channel and locale.
fn credentials_payload(channel: &Channel, locale: &Locale, credentials: Value) -> Value {
    json!({
        "locale": locale.code,
        "channel": channel.code,
        "customer": {
            "captcha": {
                "credentials": credentials,
            },
        },
    })
}

// Configuration Page

#[laravel::test]
async fn should_return_the_captcha_configuration_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app.get(captcha_page()).with_session(admin_session(&admin)).await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.configuration.index.customer.captcha.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.configuration.index.customer.captcha.credentials.title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_display_captcha_configuration_form_fields(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(captcha_page())
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html("customer[captcha][credentials][status]")
        .assert_see_html("customer[captcha][credentials][project_id]")
        .assert_see_html("customer[captcha][credentials][api_key]")
        .assert_see_html("customer[captcha][credentials][site_key]")
        .assert_see_html("customer[captcha][credentials][score_threshold]");
    Ok(())
}

#[laravel::test]
async fn should_display_existing_captcha_configuration_values(app: Application) -> laravel::Result<()> {
    let project_id = "display-test-project";
    let site_key = "6LeIxAcTAAAAAJcZVRqyHh71DISPLAY";

    set_config(&[
        ("customer.captcha.credentials.status", json!("1")),
        ("customer.captcha.credentials.project_id", json!(project_id)),
        ("customer.captcha.credentials.site_key", json!(site_key)),
    ])
    .await?;

    let admin = login_as_admin().await?;

    app.get(captcha_page())
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see(project_id)
        .assert_see(site_key);
    Ok(())
}

// Saving

#[laravel::test]
async fn should_save_captcha_configuration_with_all_required_fields(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let locale = Locale::factory().create().await?;

    let credentials = json!({
        "status": "1",
        "project_id": "test-project-123",
        "api_key": "AIzaSyD-test-api-key-123",
        "site_key": "6LeIxAcTAAAAAJcZVRqyHh71UMIEGNQ_MXjiZKhI",
        "score_threshold": "0.7",
    });

    let admin = login_as_admin().await?;

    app.post(captcha_store())
        .with_session(admin_session(&admin))
        .json(credentials_payload(&channel, &locale, credentials.clone()))
        .await
        .assert_redirect()
        .assert_session_has("success", trans("admin::app.configuration.index.save-message", &[]));

    for (field, value) in credentials.as_object().into_iter().flatten() {
        app.assert_database_has(
            "core_config",
            json!({ "code": format!("customer.captcha.credentials.{field}"), "value": value }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_update_existing_captcha_configuration(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let locale = Locale::factory().create().await?;

    set_config(&[
        ("customer.captcha.credentials.status", json!("0")),
        ("customer.captcha.credentials.project_id", json!("old-project-id")),
    ])
    .await?;

    let admin = login_as_admin().await?;

    app.post(captcha_store())
        .with_session(admin_session(&admin))
        .json(credentials_payload(
            &channel,
            &locale,
            json!({
                "status": "1",
                "project_id": "new-project-456",
                "api_key": "AIzaSyD-new-api-key",
                "site_key": "6LeIxAcTAAAAAJcZVRqyHh71UMIEGNQ_NEW",
                "score_threshold": "0.8",
            }),
        ))
        .await
        .assert_redirect()
        .assert_session_has("success", trans("admin::app.configuration.index.save-message", &[]));

    app.assert_database_has(
        "core_config",
        json!({ "code": "customer.captcha.credentials.status", "value": "1" }),
    )
    .await;

    app.assert_database_has(
        "core_config",
        json!({ "code": "customer.captcha.credentials.project_id", "value": "new-project-456" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_save_captcha_configuration_with_status_disabled(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let locale = Locale::factory().create().await?;

    set_config(&[("customer.captcha.credentials.status", json!("1"))]).await?;

    let admin = login_as_admin().await?;

    app.post(captcha_store())
        .with_session(admin_session(&admin))
        .json(credentials_payload(&channel, &locale, json!({ "status": "0" })))
        .await
        .assert_redirect();

    app.assert_database_has(
        "core_config",
        json!({ "code": "customer.captcha.credentials.status", "value": "0" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_save_captcha_configuration_with_different_score_thresholds(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    for threshold in ["0.7", "0.9"] {
        app.post(captcha_store())
            .with_session(admin_session(&admin))
            .json(credentials_payload(
                &channel,
                &locale,
                json!({ "score_threshold": threshold }),
            ))
            .await
            .assert_redirect();

        app.assert_database_has(
            "core_config",
            json!({ "code": "customer.captcha.credentials.score_threshold", "value": threshold }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_handle_special_characters_in_api_keys_and_site_keys(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let locale = Locale::factory().create().await?;

    let special_api_key = "AIzaSyD-9_8a7b6c5d4e3f2g1h0_SPECIAL-CHARS";

    let special_site_key = "6LeIxAcTAAAAAJcZVRqyHh71-_SPECIAL";

    let admin = login_as_admin().await?;

    app.post(captcha_store())
        .with_session(admin_session(&admin))
        .json(credentials_payload(
            &channel,
            &locale,
            json!({ "api_key": special_api_key, "site_key": special_site_key }),
        ))
        .await
        .assert_redirect();

    app.assert_database_has(
        "core_config",
        json!({ "code": "customer.captcha.credentials.api_key", "value": special_api_key }),
    )
    .await;

    app.assert_database_has(
        "core_config",
        json!({ "code": "customer.captcha.credentials.site_key", "value": special_site_key }),
    )
    .await;
    Ok(())
}

// Hidden Fields

#[laravel::test]
async fn should_not_store_a_blank_over_a_hidden_field_so_its_default_still_applies(
    app: Application,
) -> laravel::Result<()> {
    CoreConfig::query()
        .filter(CoreConfig::code.eq("customer.captcha.credentials.score_threshold"))
        .delete()
        .await?;

    let admin = login_as_admin().await?;

    app.post(captcha_page())
        .with_session(admin_session(&admin))
        .json(json!({
            "customer": {
                "captcha": {
                    "credentials": {
                        "status": "0",
                        "project_id": "",
                        "api_key": "",
                        "site_key": "",
                        "score_threshold": "",
                    },
                },
            },
        }))
        .await
        .assert_redirect();

    app.assert_database_missing(
        "core_config",
        json!({ "code": "customer.captcha.credentials.score_threshold" }),
    )
    .await;

    assert_eq!(
        core::refresh()
            .await?
            .config_data("customer.captcha.credentials.score_threshold"),
        json!("0.5")
    );
    Ok(())
}
