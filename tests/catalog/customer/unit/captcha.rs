//! Port of `packages/Webkul/Customer/tests/Unit/CaptchaTest.php`.
//!
//! PHP stubs `Core::getConfigData` for the captcha credentials; here the same values are saved as
//! the current channel's settings, which is what `getConfigData` reads.

use std::collections::BTreeMap;

use app::customer::captcha::Captcha;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::set_config;

/// The `beforeEach`: the credentials every test starts with.
async fn configure_captcha() -> laravel::Result<()> {
    set_config(&[
        ("customer.captcha.credentials.project_id", json!("test-project")),
        ("customer.captcha.credentials.api_key", json!("test-api-key")),
        ("customer.captcha.credentials.site_key", json!("test-site-key")),
        ("customer.captcha.credentials.score_threshold", json!(0.5)),
        ("customer.captcha.credentials.status", json!(true)),
    ])
    .await
}

/// `Core::shouldReceive('getConfigData')->with($code)->andReturn($value)`.
async fn configure(code: &str, value: Value) -> laravel::Result<()> {
    set_config(&[(code, value)]).await
}

fn rules(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// `Http::response([...], 200)` for a Google assessment.
fn assessment(valid: bool, score: f64) -> client::FakeResponse {
    client::response().status(200).json(json!({
        "tokenProperties": { "valid": valid },
        "riskAnalysis": { "score": score },
    }))
}

// Configuration

#[laravel::test]
async fn should_return_true_when_captcha_is_active(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(true)).await?;

    let captcha = Captcha::new();
    let is_active = captcha.is_active();

    assert!(is_active);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_captcha_is_inactive(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let captcha = Captcha::new();
    let is_active = captcha.is_active();

    assert!(!is_active);
    Ok(())
}

#[laravel::test]
async fn should_return_the_project_id_from_configuration(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let expected_project_id = "test-project-123";

    configure("customer.captcha.credentials.project_id", json!(expected_project_id)).await?;

    let captcha = Captcha::new();
    let project_id = captcha.project_id();

    assert_eq!(project_id.as_deref(), Some(expected_project_id));
    Ok(())
}

#[laravel::test]
async fn should_return_the_api_key_from_configuration(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let expected_api_key = "test-api-key-123";

    configure("customer.captcha.credentials.api_key", json!(expected_api_key)).await?;

    let captcha = Captcha::new();
    let api_key = captcha.api_key();

    assert_eq!(api_key.as_deref(), Some(expected_api_key));
    Ok(())
}

#[laravel::test]
async fn should_return_the_site_key_from_configuration(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let expected_site_key = "test-site-key-123";

    configure("customer.captcha.credentials.site_key", json!(expected_site_key)).await?;

    let captcha = Captcha::new();
    let site_key = captcha.site_key();

    assert_eq!(site_key.as_deref(), Some(expected_site_key));
    Ok(())
}

#[laravel::test]
async fn should_return_the_score_threshold_from_configuration(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let expected_threshold = 0.7;

    configure(
        "customer.captcha.credentials.score_threshold",
        json!(expected_threshold),
    )
    .await?;

    let captcha = Captcha::new();
    let threshold = captcha.score_threshold();

    assert_eq!(threshold, expected_threshold);
    Ok(())
}

#[laravel::test]
async fn should_return_the_default_score_threshold_when_none_is_configured(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.score_threshold", Value::Null).await?;

    let captcha = Captcha::new();
    let threshold = captcha.score_threshold();

    assert_eq!(threshold, 0.0);
    Ok(())
}

#[laravel::test]
async fn should_return_the_client_endpoint(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let expected = "https://www.google.com/recaptcha/enterprise.js";

    let captcha = Captcha::new();
    let endpoint = captcha.client_endpoint();

    assert_eq!(endpoint, expected);
    Ok(())
}

#[laravel::test]
async fn should_return_the_site_verify_endpoint_for_the_project_id(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let project_id = "test-project-123";

    configure("customer.captcha.credentials.project_id", json!(project_id)).await?;

    let captcha = Captcha::new();
    let endpoint = captcha.site_verify_endpoint();

    assert_eq!(
        endpoint,
        format!("https://recaptchaenterprise.googleapis.com/v1/projects/{project_id}/assessments")
    );
    Ok(())
}

// Rendering

#[laravel::test]
async fn should_render_an_empty_string_when_captcha_is_inactive(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let captcha = Captcha::new();
    let rendered = captcha.render()?;

    assert_eq!(rendered, "");
    Ok(())
}

#[laravel::test]
async fn should_render_the_captcha_view_when_captcha_is_active(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(true)).await?;

    let captcha = Captcha::new();
    let rendered = captcha.render()?;

    assert_ne!(rendered, "");
    Ok(())
}

#[laravel::test]
async fn should_render_an_empty_string_for_the_script_when_captcha_is_inactive(
    _app: Application,
) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let captcha = Captcha::new();
    let rendered = captcha.render_js()?;

    assert_eq!(rendered, "");
    Ok(())
}

#[laravel::test]
async fn should_render_the_script_when_captcha_is_active(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(true)).await?;

    let captcha = Captcha::new();
    let rendered = captcha.render_js()?;

    assert_ne!(rendered, "");
    Ok(())
}

// Response Validation

#[laravel::test]
async fn should_return_false_when_validating_an_empty_response(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_validating_a_null_response(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;

    let captcha = Captcha::new();
    let result = captcha.validate_response(None).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_the_api_key_is_not_configured(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.api_key", Value::Null).await?;

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_the_project_id_is_not_configured(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.project_id", Value::Null).await?;

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_the_site_key_is_not_configured(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.site_key", Value::Null).await?;

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_true_when_validation_succeeds_with_a_score_above_the_threshold(
    _app: Application,
) -> laravel::Result<()> {
    configure_captcha().await?;
    let _http = client::fake().with("*", assessment(true, 0.9));

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_validation_fails_with_a_score_below_the_threshold(
    _app: Application,
) -> laravel::Result<()> {
    configure_captcha().await?;
    let _http = client::fake().with("*", assessment(true, 0.3));

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_validate_a_score_exactly_at_the_threshold(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let _http = client::fake().with("*", assessment(true, 0.5));

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_the_token_is_invalid(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let _http = client::fake().with("*", assessment(false, 0.9));

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_the_api_request_fails(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let _http = client::fake().with("*", client::response().status(500).json(json!([])));

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_the_response_structure_is_invalid(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let _http = client::fake().with(
        "*",
        client::response().status(200).json(json!({ "invalid": "response" })),
    );

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_return_false_when_an_exception_occurs_during_validation(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    // PHP's fake throws `new Exception('API Error')`; the request failing outright is the client's
    // equivalent.
    let _http = client::fake().with("*", client::failed_connection());

    let captcha = Captcha::new();
    let result = captcha.validate_response(Some("test-token")).await;

    assert!(!result);
    Ok(())
}

#[laravel::test]
async fn should_send_the_correct_payload_to_the_google_api(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    let http = client::fake().with("*", assessment(true, 0.9));

    let captcha = Captcha::new();
    captcha.validate_response(Some("test-token-value")).await;

    http.assert_sent(|request| {
        let data = request.data();
        let url = request.url();

        url.contains("?key=test-api-key")
            && data["event"]["token"] == "test-token-value"
            && data["event"]["siteKey"] == "test-site-key"
            && data["event"]["expectedAction"] == "submit"
    });
    Ok(())
}

// Form Validation

#[laravel::test]
async fn should_add_the_captcha_validation_rule_when_active(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(true)).await?;

    let existing_rules = rules(&[("email", "required|email")]);

    let captcha = Captcha::new();
    let rules = captcha.validations(existing_rules);

    assert!(rules.contains_key("recaptcha_token"));
    assert_eq!(rules["recaptcha_token"], "required|captcha");
    assert_eq!(rules["email"], "required|email");
    Ok(())
}

#[laravel::test]
async fn should_not_add_the_captcha_validation_rule_when_inactive(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let existing_rules = rules(&[("email", "required|email")]);

    let captcha = Captcha::new();
    let rules = captcha.validations(existing_rules);

    assert!(!rules.contains_key("recaptcha_token"));
    assert_eq!(rules["email"], "required|email");
    Ok(())
}

#[laravel::test]
async fn should_add_the_captcha_validation_messages_when_active(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(true)).await?;

    let existing_messages = rules(&[("email.required", "Email is required")]);

    let captcha = Captcha::new();
    let messages = captcha.validation_messages(existing_messages);

    assert!(messages.contains_key("recaptcha_token.required"));
    assert!(messages.contains_key("recaptcha_token.captcha"));
    assert_eq!(messages["email.required"], "Email is required");
    Ok(())
}

#[laravel::test]
async fn should_not_add_the_captcha_validation_messages_when_inactive(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let existing_messages = rules(&[("email.required", "Email is required")]);

    let captcha = Captcha::new();
    let messages = captcha.validation_messages(existing_messages);

    assert!(!messages.contains_key("recaptcha_token.required"));
    assert!(!messages.contains_key("recaptcha_token.captcha"));
    assert_eq!(messages["email.required"], "Email is required");
    Ok(())
}

#[laravel::test]
async fn should_return_no_validation_rules_when_captcha_is_inactive(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let captcha = Captcha::new();
    let rules = captcha.validations(BTreeMap::new());

    assert!(rules.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_return_no_validation_messages_when_captcha_is_inactive(_app: Application) -> laravel::Result<()> {
    configure_captcha().await?;
    configure("customer.captcha.credentials.status", json!(false)).await?;

    let captcha = Captcha::new();
    let messages = captcha.validation_messages(BTreeMap::new());

    assert!(messages.is_empty());
    Ok(())
}
