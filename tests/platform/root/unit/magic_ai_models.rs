//! Port of `tests/Unit/MagicAiModelsTest.php`.
//!
//! The PHP datasets are computed from `AiProvider::textProviders()` and `imageProviders()`; Pest
//! names a row after each provider's value, so each row here is the provider that name carries.
//! PHP subclasses `MagicAI` to reach the protected `prepareProvider()`; in Rust it is the public
//! `magic_ai::prepare_provider`. `->throws(RuntimeException::class, $message)` checks the error's
//! message contains the given one.

use app::magic_ai::{self, provider};
use laravel::testing::prelude::*;

/// The provider Magic AI's model resolution picks.
async fn magic_ai_provider_for(model: Option<&str>) -> laravel::Result<Option<String>> {
    magic_ai::prepare_provider(model).await
}

// ============================================================================
// Model Registry
// ============================================================================

#[laravel::test]
async fn should_offer_each_model_id_under_a_single_provider(_app: Application) {
    let values: Vec<&str> = provider::text_models()
        .into_iter()
        .chain(provider::image_models())
        .map(|model| model.value)
        .collect();

    let mut unique = values.clone();
    unique.sort_unstable();
    unique.dedup();

    assert_eq!(values.len(), unique.len());
}

fn recommends_a_default_text_model(provider_value: &str) {
    let model = provider::default_text_model(provider_value).expect("the provider recommends a text model");

    assert_eq!(model.provider().value(), provider_value);
    assert!(model.is_text_model());
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__anthropic(_app: Application) {
    recommends_a_default_text_model("anthropic");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__deepseek(_app: Application) {
    recommends_a_default_text_model("deepseek");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__gemini(_app: Application) {
    recommends_a_default_text_model("gemini");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__groq(_app: Application) {
    recommends_a_default_text_model("groq");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__mistral(_app: Application) {
    recommends_a_default_text_model("mistral");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__ollama(_app: Application) {
    recommends_a_default_text_model("ollama");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__openai(_app: Application) {
    recommends_a_default_text_model("openai");
}

#[laravel::test]
async fn should_recommend_a_default_text_model_the_provider_itself_offers__xai(_app: Application) {
    recommends_a_default_text_model("xai");
}

fn recommends_a_default_image_model(provider_value: &str) {
    let model = provider::default_image_model(provider_value).expect("the provider recommends an image model");

    assert_eq!(model.provider().value(), provider_value);
    assert!(model.is_image_model());
}

#[laravel::test]
async fn should_recommend_a_default_image_model_the_provider_itself_offers__gemini(_app: Application) {
    recommends_a_default_image_model("gemini");
}

#[laravel::test]
async fn should_recommend_a_default_image_model_the_provider_itself_offers__openai(_app: Application) {
    recommends_a_default_image_model("openai");
}

#[laravel::test]
async fn should_recommend_a_default_image_model_the_provider_itself_offers__xai(_app: Application) {
    recommends_a_default_image_model("xai");
}

// ============================================================================
// Provider Resolution
// ============================================================================

#[laravel::test]
async fn should_refuse_a_model_no_provider_offers_rather_than_falling_back_to_another_provider(_app: Application) {
    let error = magic_ai_provider_for(Some("gpt-image-9-does-not-exist"))
        .await
        .expect_err("the model is refused");

    assert!(
        error
            .to_string()
            .contains("AI model [gpt-image-9-does-not-exist] is not one of the models Magic AI offers."),
        "unexpected error: {error}"
    );
}

#[laravel::test]
async fn should_leave_the_provider_to_the_sdk_when_no_model_is_given(_app: Application) -> laravel::Result<()> {
    assert_eq!(magic_ai_provider_for(None).await?, None);
    Ok(())
}
