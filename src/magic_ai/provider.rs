//! Port of `Webkul\MagicAI\AiProvider`: the registry of providers and the models each offers.

use super::models::{AiModel, Lab, PROVIDERS, ProviderEntry};

/// `AiProvider::label($provider)`: the provider's name, or the value capitalized for one that
/// isn't registered.
pub fn label(provider: &str) -> String {
    match find_provider(provider) {
        Some(entry) => entry.label.to_owned(),
        None => crate::support::php::ucfirst(provider),
    }
}

/// `AiProvider::isProviderSupported($provider)`.
pub fn is_provider_supported(provider: &str) -> bool {
    find_provider(provider).is_some()
}

/// `AiProvider::resolveModel($model)`: the model of that id, whichever provider offers it.
pub fn resolve_model(model: &str) -> Option<AiModel> {
    all_models().find(|candidate| candidate.value == model)
}

/// `AiProvider::textModels()`: every text model of every registered provider.
pub fn text_models() -> Vec<AiModel> {
    all_models().filter(AiModel::is_text_model).collect()
}

/// `AiProvider::imageModels()`: every image model of every registered provider.
pub fn image_models() -> Vec<AiModel> {
    all_models().filter(AiModel::is_image_model).collect()
}

/// `AiProvider::textProviders()`: the providers offering at least one text model.
pub fn text_providers() -> Vec<Lab> {
    providers_with_models(AiModel::is_text_model)
}

/// `AiProvider::imageProviders()`: the providers offering at least one image model.
pub fn image_providers() -> Vec<Lab> {
    providers_with_models(AiModel::is_image_model)
}

/// `AiProvider::defaultTextModel($provider)`: the text model recommended for `provider`, or `None`
/// for a provider that isn't registered.
pub fn default_text_model(provider: &str) -> Option<AiModel> {
    find_provider(provider)?.default_text_model.and_then(resolve_model)
}

/// `AiProvider::defaultImageModel($provider)`: the image model recommended for `provider`, or
/// `None` for a provider that isn't registered or offers no image model.
pub fn default_image_model(provider: &str) -> Option<AiModel> {
    find_provider(provider)?.default_image_model.and_then(resolve_model)
}

/// `AiProvider::modelsForProviders($enabledProviders, $type)`: the `{title, value}` options of the
/// enabled providers' image or text models, each title prefixed with its provider's name.
pub fn models_for_providers(enabled: &[String], image: bool) -> Vec<serde_json::Value> {
    let mut models = Vec::new();
    for provider in enabled {
        let Some(entry) = find_provider(provider) else {
            continue;
        };
        for model in all_models().filter(|model| model.is_image_model() == image && model.provider == entry.provider) {
            models.push(serde_json::json!({
                "title": format!("{}: {}", label(provider), model.label),
                "value": model.value,
            }));
        }
    }
    models
}

/// `allModels()`: each provider's models, in registration order.
fn all_models() -> impl Iterator<Item = AiModel> {
    PROVIDERS.iter().flat_map(|entry| entry.models.iter().copied())
}

/// `findProvider($provider)`.
fn find_provider(provider: &str) -> Option<&'static ProviderEntry> {
    PROVIDERS.iter().find(|entry| entry.provider.value() == provider)
}

/// `providersWithModels($predicate)`: the providers, in `Lab::cases()` order, with a model
/// passing the predicate.
fn providers_with_models(predicate: fn(&AiModel) -> bool) -> Vec<Lab> {
    PROVIDERS
        .iter()
        .map(|entry| entry.provider)
        .filter(|provider| all_models().any(|model| model.provider == *provider && predicate(&model)))
        .collect()
}
