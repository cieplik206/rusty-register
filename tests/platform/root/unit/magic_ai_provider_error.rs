//! Port of `tests/Unit/MagicAiProviderErrorTest.php`.
//!
//! PHP builds the SDK's `RequestException` around a response with the given body. Here the HTTP
//! client is faked to answer with that body and status, and the request's `ensure_successful`
//! gives the error. Laravel for Rust words a failed status as "the HTTP request to {url} returned
//! {status}" where PHP says "HTTP request returned status code {status}", so the fallback is
//! checked against that wording.

use app::magic_ai::provider_error;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The error the SDK fails with when a provider refuses a request with the given body.
async fn provider_request_exception(body: Value, status: u16) -> laravel::Error {
    let body = match body {
        Value::String(body) => body,
        body => body.to_string(),
    };

    let _http = client::fake().with("provider.test/*", client::response().status(status).body(body));

    let error = client::post("https://provider.test/v1/generate")
        .ensure_successful()
        .await
        .expect_err("the provider refuses the request");

    laravel::Error::from(error)
}

// ============================================================================
// Provider Messages
// ============================================================================

async fn reads_the_message(body: Value, expected: &str) {
    assert_eq!(
        provider_error::message(&provider_request_exception(body, 400).await),
        expected
    );
}

#[laravel::test]
async fn should_read_the_message_a_provider_returned__dataset_openai(_app: Application) {
    reads_the_message(
        json!({ "error": { "message": "Your request was rejected by the safety system.", "type": "image_generation_user_error" } }),
        "Your request was rejected by the safety system.",
    )
    .await;
}

#[laravel::test]
async fn should_read_the_message_a_provider_returned__dataset_anthropic(_app: Application) {
    reads_the_message(
        json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "max_tokens is too large." } }),
        "max_tokens is too large.",
    )
    .await;
}

#[laravel::test]
async fn should_read_the_message_a_provider_returned__dataset_gemini(_app: Application) {
    reads_the_message(
        json!({ "error": { "code": 400, "message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT" } }),
        "API key not valid. Please pass a valid API key.",
    )
    .await;
}

#[laravel::test]
async fn should_read_the_message_a_provider_returned__dataset_ollama(_app: Application) {
    reads_the_message(
        json!({ "error": "model \"llama3.2:3b\" not found, try pulling it first" }),
        "model \"llama3.2:3b\" not found, try pulling it first",
    )
    .await;
}

#[laravel::test]
async fn should_read_the_message_a_provider_returned__dataset_a_bare_message(_app: Application) {
    reads_the_message(json!({ "message": "Quota exceeded." }), "Quota exceeded.").await;
}

#[laravel::test]
async fn should_read_the_message_a_provider_returned__dataset_whitespace_around_it(_app: Application) {
    reads_the_message(json!({ "error": { "message": "  Trimmed.\n" } }), "Trimmed.").await;
}

async fn falls_back_to_the_exception_message(body: Value) {
    let message = provider_error::message(&provider_request_exception(body, 400).await);

    assert!(
        message.starts_with("the HTTP request to ") && message.contains(" returned 400"),
        "unexpected message: {message}"
    );
}

#[laravel::test]
async fn should_fall_back_to_the_exception_message_when_the_body_carries_none__dataset_an_empty_body(
    _app: Application,
) {
    falls_back_to_the_exception_message(json!("")).await;
}

#[laravel::test]
async fn should_fall_back_to_the_exception_message_when_the_body_carries_none__dataset_html(_app: Application) {
    falls_back_to_the_exception_message(json!("<html><body>Bad Gateway</body></html>")).await;
}

#[laravel::test]
async fn should_fall_back_to_the_exception_message_when_the_body_carries_none__dataset_an_unexpected_shape(
    _app: Application,
) {
    falls_back_to_the_exception_message(json!({ "detail": { "code": 12 } })).await;
}

#[laravel::test]
async fn should_fall_back_to_the_exception_message_when_the_body_carries_none__dataset_an_empty_message(
    _app: Application,
) {
    falls_back_to_the_exception_message(json!({ "error": { "message": "   " } })).await;
}

#[laravel::test]
async fn should_use_the_exception_message_when_the_failure_never_reached_the_provider(_app: Application) {
    assert_eq!(
        provider_error::message(&laravel::Error::msg(
            "AI provider [openai] is not supported by the Laravel AI SDK."
        )),
        "AI provider [openai] is not supported by the Laravel AI SDK."
    );
}
