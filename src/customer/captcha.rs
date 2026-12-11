//! Port of `packages/Webkul/Customer/src/Captcha.php`: Google reCAPTCHA Enterprise on the
//! storefront's customer forms.

use std::collections::BTreeMap;

use laravel::http::client;
use laravel::view::view;
use serde_json::{Value, json};

use crate::product::data::{is_empty, to_number};
use crate::support::core::{self, config::display};

/// Port of `Webkul\Customer\Captcha`, which reads its credentials from the
/// `customer.captcha.credentials.*` settings of the current channel and locale when it is made.
#[derive(Clone, Debug, Default)]
pub struct Captcha {
    project_id: Option<String>,
    api_key: Option<String>,
    site_key: Option<String>,
    score_threshold: f64,
}

impl Captcha {
    /// `Captcha::CLIENT_ENDPOINT`.
    pub const CLIENT_ENDPOINT: &str = "https://www.google.com/recaptcha/enterprise.js";

    /// `Captcha::SITE_VERIFY_ENDPOINT`, with its `{project_id}` placeholder.
    pub const SITE_VERIFY_ENDPOINT: &str =
        "https://recaptchaenterprise.googleapis.com/v1/projects/{project_id}/assessments";

    /// `new Captcha`, with `initialize()`.
    pub fn new() -> Self {
        let captcha = Self::default();

        Self {
            project_id: captcha.project_id(),
            api_key: captcha.api_key(),
            site_key: captcha.site_key(),
            score_threshold: captcha.score_threshold(),
        }
    }

    /// Port of `Captcha::isActive`: whether the `status` setting is on.
    pub fn is_active(&self) -> bool {
        core::try_current()
            .is_some_and(|core| core::config::is_truthy(&core.config_data("customer.captcha.credentials.status")))
    }

    /// Port of `Captcha::getProjectId`.
    pub fn project_id(&self) -> Option<String> {
        config_string("customer.captcha.credentials.project_id")
    }

    /// Port of `Captcha::getApiKey`.
    pub fn api_key(&self) -> Option<String> {
        config_string("customer.captcha.credentials.api_key")
    }

    /// Port of `Captcha::getSiteKey`.
    pub fn site_key(&self) -> Option<String> {
        config_string("customer.captcha.credentials.site_key")
    }

    /// Port of `Captcha::getScoreThreshold`: the configured threshold, `0.0` when none is set.
    pub fn score_threshold(&self) -> f64 {
        to_number(&config_value("customer.captcha.credentials.score_threshold")).unwrap_or(0.0)
    }

    /// Port of `Captcha::getClientEndpoint`.
    pub fn client_endpoint(&self) -> String {
        Self::CLIENT_ENDPOINT.to_owned()
    }

    /// Port of `Captcha::getSiteVerifyEndpoint`: the assessments endpoint of the project.
    pub fn site_verify_endpoint(&self) -> String {
        Self::SITE_VERIFY_ENDPOINT.replace("{project_id}", self.project_id.as_deref().unwrap_or_default())
    }

    /// Port of `Captcha::renderJS`: the script tag loading reCAPTCHA, empty while inactive.
    pub fn render_js(&self) -> laravel::Result<String> {
        if !self.is_active() {
            return Ok(String::new());
        }

        let html = view(
            "customer.captcha.scripts",
            json!({
                "clientEndPoint": self.client_endpoint(),
                "siteKey": self.site_key,
            }),
        )
        .render()?;

        Ok(html.as_str().to_owned())
    }

    /// Port of `Captcha::render`: the captcha view, empty while inactive.
    pub fn render(&self) -> laravel::Result<String> {
        if !self.is_active() {
            return Ok(String::new());
        }

        let html = view(
            "customer.captcha.view",
            json!({ "htmlAttributes": html_attributes(&attributes()) }),
        )
        .render()?;

        Ok(html.as_str().to_owned())
    }

    /// Port of `Captcha::validateResponse`: whether Google assesses the token as valid with a
    /// score at or above the threshold. Any failure answers `false`.
    pub async fn validate_response(&self, response: Option<&str>) -> bool {
        let Some(response) = response.filter(|response| !is_empty(&json!(response))) else {
            tracing::error!("reCAPTCHA: Validation failed - empty response token.");

            return false;
        };

        let configured = |value: &Option<String>| !is_empty(&json!(value));

        if !configured(&self.api_key) || !configured(&self.project_id) || !configured(&self.site_key) {
            tracing::error!("reCAPTCHA: Validation failed - API Key, Project ID, or Site Key is not configured.");

            return false;
        }

        let endpoint = format!(
            "{}?key={}",
            self.site_verify_endpoint(),
            self.api_key.as_deref().unwrap_or_default()
        );

        let payload = json!({
            "event": {
                "token": response,
                "siteKey": self.site_key,
                "expectedAction": "submit",
            },
        });

        tracing::info!(%endpoint, %payload, "reCAPTCHA: Sending assessment request.");

        let api_response = match client::post(&endpoint).json(&payload).await {
            Ok(api_response) => api_response,
            Err(error) => {
                tracing::error!(message = %error, "reCAPTCHA: Exception during validation request.");

                return false;
            }
        };

        let result: Value = api_response.json().unwrap_or(Value::Null);

        if is_empty(&result) || !api_response.successful() {
            tracing::error!(response = %result, "reCAPTCHA: Failed to get valid response from Google.");

            return false;
        }

        tracing::info!(response = %result, "reCAPTCHA: Assessment response received.");

        let valid = &result["tokenProperties"]["valid"];
        let score = &result["riskAnalysis"]["score"];

        if !valid.is_null() && !is_empty(valid) && !score.is_null() {
            let is_valid = to_number(score).unwrap_or(0.0) >= self.score_threshold;

            tracing::info!(
                %score,
                threshold = self.score_threshold,
                success = is_valid,
                "reCAPTCHA: Validation result."
            );

            return is_valid;
        }

        tracing::error!(response = %result, "reCAPTCHA: Invalid response structure from Google.");

        false
    }

    /// Port of `Captcha::getValidations`: the form's rules, with `recaptcha_token` required while
    /// the captcha is active.
    pub fn validations(&self, mut rules: BTreeMap<String, String>) -> BTreeMap<String, String> {
        if self.is_active() {
            rules.insert("recaptcha_token".into(), "required|captcha".into());
        }
        rules
    }

    /// Port of `Captcha::getValidationMessages`: the form's messages, with the captcha's own
    /// while it is active.
    pub fn validation_messages(&self, mut messages: BTreeMap<String, String>) -> BTreeMap<String, String> {
        if self.is_active() {
            messages.insert(
                "recaptcha_token.required".into(),
                crate::support::translator::trans("customer::app.validations.captcha.required", &[]),
            );
            messages.insert(
                "recaptcha_token.captcha".into(),
                crate::support::translator::trans("customer::app.validations.captcha.captcha", &[]),
            );
        }
        messages
    }
}

/// `core()->getConfigData($field)`, null outside a request.
fn config_value(field: &str) -> Value {
    core::try_current().map_or(Value::Null, |core| core.config_data(field))
}

/// `core()->getConfigData($field)` as the `?string` it is declared to return.
fn config_string(field: &str) -> Option<String> {
    match config_value(field) {
        Value::Null => None,
        value => Some(display(&value)),
    }
}

/// `getAttributes()`.
fn attributes() -> [(&'static str, &'static str); 3] {
    [
        ("id", "recaptcha-token"),
        ("name", "recaptcha_token"),
        ("type", "hidden"),
    ]
}

/// `buildHTMLAttributes($attributes)`.
fn html_attributes(attributes: &[(&str, &str)]) -> String {
    attributes
        .iter()
        .map(|(key, value)| format!("{key}=\"{value}\""))
        .collect::<Vec<_>>()
        .join(" ")
}
