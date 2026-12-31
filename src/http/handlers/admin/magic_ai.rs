//! Port of `Webkul\Admin\Http\Controllers\MagicAIController`: text and images generated for the
//! admin's editors.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::magic_ai::{ImageOptions, MagicAi, provider_error};
use crate::support::core::{self, config};
use crate::support::translator::trans;

/// `ContentGenerationRequest`.
#[laravel::input]
#[validate(anyone)]
pub struct ContentGeneration {
    #[validate(required)]
    prompt: String,
    model: Option<String>,
}

/// `ImageGenerationRequest`.
#[laravel::input]
#[validate(anyone)]
pub struct ImageGeneration {
    #[validate(required)]
    prompt: String,
    model: Option<String>,
    #[validate(min_value(1), max_value(10), invalid = "The :attribute field must be an integer.")]
    n: Option<i64>,
    #[validate(required, one_of(["1:1", "2:3", "3:2"]))]
    size: String,
    #[validate(one_of(["high", "medium", "low"]))]
    quality: Option<String>,
}

/// `admin.magic_ai.content`: the generated text as `content`, a `403` while text generation is
/// off, or a `500` with the provider's message.
pub async fn content(magic_ai: Inject<MagicAi>, Valid(form): Valid<ContentGeneration>) -> laravel::Result<Response> {
    if !enabled("magic_ai.admin_features.text_generation.enabled").await? {
        return Ok(forbidden());
    }

    match magic_ai.generate_content(&form.prompt, form.model.as_deref()).await {
        Ok(content) => Ok(Json(json!({ "content": content })).into_response()),
        Err(error) => Ok(failure(&error)),
    }
}

/// `admin.magic_ai.image`: the generated images as `images`, a `403` while image generation is
/// off, or a `500` with the provider's message.
pub async fn image(magic_ai: Inject<MagicAi>, Valid(form): Valid<ImageGeneration>) -> laravel::Result<Response> {
    if !enabled("magic_ai.admin_features.image_generation.enabled").await? {
        return Ok(forbidden());
    }

    let options = ImageOptions {
        n: form.n,
        size: Some(form.size),
        quality: form.quality,
    };

    match magic_ai
        .generate_image(&form.prompt, &options, form.model.as_deref())
        .await
    {
        Ok(images) => Ok(Json(json!({ "images": images })).into_response()),
        Err(error) => Ok(failure(&error)),
    }
}

/// Magic AI and the feature are both turned on.
async fn enabled(feature: &str) -> laravel::Result<bool> {
    let core = core::load().await?;

    Ok(
        config::is_truthy(&core.config_data("magic_ai.general.settings.enabled"))
            && config::is_truthy(&core.config_data(feature)),
    )
}

fn forbidden() -> Response {
    let body: Value = json!({ "message": trans("admin::app.errors.401.title", &[]) });

    (StatusCode::FORBIDDEN, Json(body)).into_response()
}

fn failure(error: &laravel::Error) -> Response {
    let body: Value = json!({ "message": provider_error::message(error) });

    (StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response()
}
