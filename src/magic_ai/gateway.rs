//! Port of the parts of the Laravel AI SDK (`laravel/ai`) Magic AI calls: an agent's text prompt
//! with system instructions and image attachments (`Promptable::prompt` through each provider's
//! text gateway) and `Image::of(..)->generate(..)` through the image gateways. Requests go through
//! the framework's HTTP client, so `client::fake()` answers them in tests.
//!
//! Each provider is sent exactly what its PHP gateway sends for an agent without tools, structured
//! output or provider options, which is all Bagisto prompts with.

use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::http::client::{self, PendingRequest};
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

use crate::config::ai::Ai;
use crate::support::core::config;
use crate::support::core::sanitizer::mime_type;

/// `Promptable::getTimeout()`: an agent without a timeout of its own waits a minute.
const TEXT_TIMEOUT: i64 = 60;

/// The image gateways' `$timeout ?? 120`.
const IMAGE_TIMEOUT: i64 = 120;

/// `config/ai.php`'s fallback for `OLLAMA_BASE_URL`.
const OLLAMA_DEFAULT_URL: &str = "http://localhost:11434";

/// The exceptions the SDK raises itself, rather than the HTTP client's `RequestException` for a
/// refused request, which passes through unchanged so [`super::provider_error`] reads its body.
#[derive(Debug, thiserror::Error)]
pub enum AiError {
    /// `AiException`: a provider answered with an error the gateway recognised.
    #[error("{0}")]
    Failed(String),
    /// `RateLimitedException`: the provider answered `429`.
    #[error("Application rate limited by AI provider [{provider}].")]
    RateLimited {
        provider: String,
        #[source]
        source: client::Error,
    },
    /// `InsufficientCreditsException`: the provider answered `402` or said so in its message.
    #[error("AI provider [{provider}] has insufficient credits or quota.")]
    InsufficientCredits {
        provider: String,
        #[source]
        source: client::Error,
    },
    /// `ProviderOverloadedException`: the provider answered with its "overloaded" status.
    #[error("AI provider [{provider}] is overloaded.")]
    Overloaded {
        provider: String,
        #[source]
        source: client::Error,
    },
}

/// `Laravel\Ai\Files\LocalImage`: an image on disk sent along with a prompt.
#[derive(Debug, Clone)]
pub struct LocalImage {
    path: PathBuf,
}

impl LocalImage {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The file's type as fileinfo reads it from the contents, and the contents in base64.
    async fn load(&self) -> laravel::Result<(String, String)> {
        let contents = tokio::fs::read(&self.path).await?;

        Ok((mime_type(&contents), BASE64.encode(&contents)))
    }
}

/// `Laravel\Ai\Responses\Data\GeneratedImage`: the image in base64 and its type.
#[derive(Debug, Clone)]
pub struct GeneratedImage {
    pub image: String,
    pub mime: String,
}

/// The SDK's text drivers among the providers Magic AI registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Driver {
    Anthropic,
    DeepSeek,
    Gemini,
    Groq,
    Mistral,
    Ollama,
    OpenAi,
    Xai,
}

/// A configured provider (`config('ai.providers.{name}')`), as `AiManager::instance()` builds it.
struct Provider {
    name: String,
    driver: Driver,
}

impl Provider {
    /// `AiManager::instance($name)`.
    fn resolve(name: &str) -> laravel::Result<Self> {
        let Some(driver) = config::get(&format!("ai.providers.{name}.driver")).and_then(Value::as_str) else {
            return Err(laravel::Error::msg(format!("Instance [{name}] is not defined.")));
        };

        let driver = match driver {
            "anthropic" => Driver::Anthropic,
            "deepseek" => Driver::DeepSeek,
            "gemini" => Driver::Gemini,
            "groq" => Driver::Groq,
            "mistral" => Driver::Mistral,
            "ollama" => Driver::Ollama,
            "openai" => Driver::OpenAi,
            "xai" => Driver::Xai,
            other => {
                return Err(laravel::Error::msg(format!(
                    "AI driver [{other}] is not supported: Magic AI only offers the Anthropic, DeepSeek, Gemini, Groq, Mistral, Ollama, OpenAI and xAI providers."
                )));
            }
        };

        Ok(Self {
            name: name.to_owned(),
            driver,
        })
    }

    /// A string setting of the provider's configuration.
    fn setting(&self, key: &str) -> Option<String> {
        config::get(&format!("ai.providers.{}.{key}", self.name))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// `providerCredentials()['key']`: the key the admin panel stored, else the environment's.
    fn key(&self) -> String {
        self.setting("key")
            .filter(|key| !key.is_empty())
            .or_else(|| laravel::config().section::<Ai>().key(&self.name).map(str::to_owned))
            .unwrap_or_default()
    }

    /// The gateway's base URL: the configured `url`, else the driver's own API.
    fn base_url(&self) -> String {
        let mut url = self.setting("url");

        // The dump resolved `env('OLLAMA_BASE_URL', ..)` to its fallback, which the environment
        // still overrides unless the admin panel stored a URL of its own.
        if self.driver == Driver::Ollama
            && url.as_deref() == Some(OLLAMA_DEFAULT_URL)
            && let Some(env) = laravel::config().section::<Ai>().ollama_url.clone()
        {
            url = Some(env);
        }

        let url = url.unwrap_or_else(|| {
            match self.driver {
                Driver::Anthropic => "https://api.anthropic.com/v1",
                Driver::DeepSeek => "https://api.deepseek.com/v1",
                Driver::Gemini => "https://generativelanguage.googleapis.com/v1beta/",
                Driver::Groq => "https://api.groq.com/openai/v1",
                Driver::Mistral => "https://api.mistral.ai/v1",
                Driver::Ollama => OLLAMA_DEFAULT_URL,
                Driver::OpenAi => "https://api.openai.com/v1",
                Driver::Xai => "https://api.x.ai/v1",
            }
            .to_owned()
        });

        url.trim_end_matches('/').to_owned()
    }

    /// `defaultTextModel()`.
    fn default_text_model(&self) -> String {
        self.setting("models.text.default").unwrap_or_else(|| {
            match self.driver {
                Driver::Anthropic => "claude-sonnet-4-6",
                Driver::DeepSeek => "deepseek-chat",
                Driver::Gemini => "gemini-3.5-flash",
                Driver::Groq => "openai/gpt-oss-120b",
                Driver::Mistral => "mistral-medium-latest",
                Driver::Ollama => "llama3.1:8b",
                Driver::OpenAi => "gpt-5.4",
                Driver::Xai => "grok-4-1-fast-reasoning",
            }
            .to_owned()
        })
    }

    /// `defaultImageModel()`, for the providers that implement `ImageProvider`.
    fn default_image_model(&self) -> String {
        self.setting("models.image.default").unwrap_or_else(|| {
            match self.driver {
                Driver::Gemini => "gemini-3.1-flash-image-preview",
                Driver::Xai => "grok-imagine-image",
                _ => "gpt-image-2",
            }
            .to_owned()
        })
    }

    /// The PHP provider class, which the SDK names when a provider lacks a capability.
    fn class(&self) -> &'static str {
        match self.driver {
            Driver::Anthropic => "Laravel\\Ai\\Providers\\AnthropicProvider",
            Driver::DeepSeek => "Laravel\\Ai\\Providers\\DeepSeekProvider",
            Driver::Gemini => "Laravel\\Ai\\Providers\\GeminiProvider",
            Driver::Groq => "Laravel\\Ai\\Providers\\GroqProvider",
            Driver::Mistral => "Laravel\\Ai\\Providers\\MistralProvider",
            Driver::Ollama => "Laravel\\Ai\\Providers\\OllamaProvider",
            Driver::OpenAi => "Laravel\\Ai\\Providers\\OpenAiProvider",
            Driver::Xai => "Laravel\\Ai\\Providers\\XaiProvider",
        }
    }

    /// The gateway's `client()`: its base URL, credentials and timeout. Refused requests fail.
    fn client(&self, timeout: i64) -> PendingRequest {
        let key = self.key();
        let request = client::base_url(self.base_url())
            .timeout(timeout.seconds())
            .ensure_successful();

        match self.driver {
            Driver::Anthropic => request
                .header("x-api-key", key)
                .header(
                    "anthropic-version",
                    self.setting("version").unwrap_or_else(|| "2023-06-01".to_owned()),
                )
                .header(
                    "anthropic-beta",
                    self.setting("anthropic_beta")
                        .unwrap_or_else(|| "web-fetch-2025-09-10".to_owned()),
                ),
            Driver::Gemini => request.header("x-goog-api-key", key),
            Driver::Ollama if key.trim().is_empty() => request,
            _ if key.is_empty() => request.header("authorization", "Bearer"),
            _ => request.token(key),
        }
    }

    /// `HandlesFailoverErrors::withErrorHandling()`: the answer to a request, with the refusals
    /// the SDK fails over on raised as its own exceptions.
    async fn send(&self, request: PendingRequest) -> laravel::Result<Value> {
        match request.await {
            Ok(response) => Ok(response.json::<Value>().unwrap_or(Value::Null)),
            Err(error) => Err(self.failover_error(error)),
        }
    }

    fn failover_error(&self, error: client::Error) -> laravel::Error {
        let Some(response) = error.response() else {
            return error.into();
        };

        let status = response.status().as_u16();
        let provider = self.name.clone();

        if status == 429 {
            return AiError::RateLimited {
                provider,
                source: error,
            }
            .into();
        }

        if status == 402 {
            return AiError::InsufficientCredits {
                provider,
                source: error,
            }
            .into();
        }

        let overloaded = if self.driver == Driver::Anthropic { 529 } else { 503 };
        if status == overloaded {
            return AiError::Overloaded {
                provider,
                source: error,
            }
            .into();
        }

        if self.driver == Driver::Anthropic {
            let body = response.json::<Value>().unwrap_or(Value::Null);
            let message = body
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase();

            let patterns = [
                "credit balance",
                "insufficient",
                "quota exceeded",
                "exceeded your current quota",
                "billing",
            ];
            if patterns.iter().any(|pattern| message.contains(pattern)) {
                return AiError::InsufficientCredits {
                    provider,
                    source: error,
                }
                .into();
            }
        }

        error.into()
    }
}

/// `filled()` for a string.
fn filled(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.trim().is_empty())
}

/// PHP's `! $data`: an answer that decoded to nothing, or to an empty array.
fn blank(data: &Value) -> bool {
    !matches!(data, Value::Object(map) if !map.is_empty()) && !matches!(data, Value::Array(items) if !items.is_empty())
}

/// `isset($data[$key])`.
fn isset(data: &Value, key: &str) -> bool {
    data.get(key).is_some_and(|value| !value.is_null())
}

/// `sprintf('%s', $value ?? $default)`.
fn php_string(value: Option<&Value>, default: &str) -> String {
    match value {
        None | Some(Value::Null) => default.to_owned(),
        Some(value) => config::display(value),
    }
}

/// `$value ?? ''` for a string the gateway hands back as the answer.
fn text_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// `Promptable::prompt($message, attachments: .., provider: .., model: ..)` of an agent with the
/// instructions: the text the provider's model answers with. Without a provider the
/// `ai.default` one answers, without a model the provider's default text model.
pub async fn generate_text(
    provider: Option<&str>,
    model: Option<&str>,
    instructions: Option<&str>,
    message: &str,
    attachments: &[LocalImage],
) -> laravel::Result<String> {
    let name = match provider {
        Some(provider) => provider.to_owned(),
        None => config::get("ai.default")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| laravel::Error::msg("No AI providers were configured."))?,
    };

    let provider = Provider::resolve(&name)?;
    let model = model.map_or_else(|| provider.default_text_model(), str::to_owned);
    let instructions = filled(instructions);

    let mut images = Vec::with_capacity(attachments.len());
    for attachment in attachments {
        images.push(attachment.load().await?);
    }

    match provider.driver {
        Driver::OpenAi | Driver::Xai => responses_api(&provider, &model, instructions, message, &images).await,
        Driver::Anthropic => anthropic(&provider, &model, instructions, message, &images).await,
        Driver::Gemini => gemini(&provider, &model, instructions, message, &images).await,
        Driver::Groq | Driver::DeepSeek | Driver::Mistral => {
            chat_completions(&provider, &model, instructions, message, &images).await
        }
        Driver::Ollama => ollama(&provider, &model, instructions, message, &images).await,
    }
}

/// The OpenAI and xAI gateways: the Responses API.
async fn responses_api(
    provider: &Provider,
    model: &str,
    instructions: Option<&str>,
    message: &str,
    images: &[(String, String)],
) -> laravel::Result<String> {
    let mut input = Vec::new();

    if let Some(instructions) = instructions {
        input.push(json!({ "role": "system", "content": instructions }));
    }

    let mut content = vec![json!({ "type": "input_text", "text": message })];
    content.extend(
        images
            .iter()
            .map(|(mime, data)| json!({ "type": "input_image", "image_url": format!("data:{mime};base64,{data}") })),
    );
    input.push(json!({ "role": "user", "content": content }));

    let body = json!({ "model": model, "input": input });
    let data = provider
        .send(provider.client(TEXT_TIMEOUT).post("responses").json(body))
        .await?;

    let label = if provider.driver == Driver::Xai {
        "xAI"
    } else {
        "OpenAI"
    };

    if blank(&data) || isset(&data, "error") {
        return Err(AiError::Failed(format!(
            "{label} Error: [{}] {}",
            php_string(data.pointer("/error/type"), "unknown"),
            php_string(data.pointer("/error/message"), &format!("Unknown {label} error.")),
        ))
        .into());
    }

    if data.get("status").and_then(Value::as_str) == Some("failed") {
        return Err(AiError::Failed(format!(
            "{label} Error: [{}] {}",
            php_string(data.pointer("/error/code"), "unknown"),
            php_string(
                data.pointer("/error/message"),
                "The response failed without an error message."
            ),
        ))
        .into());
    }

    let last = data
        .get("output")
        .and_then(Value::as_array)
        .and_then(|output| output.last());

    Ok(text_of(last.and_then(|output| output.pointer("/content/0/text"))))
}

/// The Anthropic gateway: the Messages API.
async fn anthropic(
    provider: &Provider,
    model: &str,
    instructions: Option<&str>,
    message: &str,
    images: &[(String, String)],
) -> laravel::Result<String> {
    let mut content: Vec<Value> = images
        .iter()
        .map(
            |(mime, data)| json!({ "type": "image", "source": { "type": "base64", "media_type": mime, "data": data } }),
        )
        .collect();
    content.push(json!({ "type": "text", "text": message }));

    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("messages".into(), json!([{ "role": "user", "content": content }]));
    body.insert("max_tokens".into(), json!(64_000));
    if let Some(instructions) = instructions {
        body.insert("system".into(), json!(instructions));
    }

    let data = provider
        .send(provider.client(TEXT_TIMEOUT).post("messages").json(Value::Object(body)))
        .await?;

    if blank(&data) || data.get("type").and_then(Value::as_str) == Some("error") {
        return Err(AiError::Failed(format!(
            "Anthropic Error: [{}] {}",
            php_string(data.pointer("/error/type"), "unknown"),
            php_string(data.pointer("/error/message"), "Unknown Anthropic error."),
        ))
        .into());
    }

    Ok(data
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect())
}

/// The Gemini gateway: `models/{model}:generateContent`.
async fn gemini(
    provider: &Provider,
    model: &str,
    instructions: Option<&str>,
    message: &str,
    images: &[(String, String)],
) -> laravel::Result<String> {
    let mut parts = vec![json!({ "text": message })];
    parts.extend(
        images
            .iter()
            .map(|(mime, data)| json!({ "inlineData": { "mimeType": mime, "data": data } })),
    );

    let mut body = Map::new();
    body.insert("contents".into(), json!([{ "role": "user", "parts": parts }]));
    if let Some(instructions) = instructions {
        body.insert(
            "system_instruction".into(),
            json!({ "parts": [{ "text": instructions }] }),
        );
    }

    let data = provider
        .send(
            provider
                .client(TEXT_TIMEOUT)
                .post(format!("models/{model}:generateContent"))
                .json(Value::Object(body)),
        )
        .await?;

    if blank(&data) || isset(&data, "error") {
        return Err(AiError::Failed(format!(
            "Gemini Error: [{}] {}",
            php_string(data.pointer("/error/code"), "unknown"),
            php_string(data.pointer("/error/message"), "Unknown Gemini error."),
        ))
        .into());
    }

    Ok(data
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|part| !part.get("thought").is_some_and(config::is_truthy))
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect())
}

/// The Groq, DeepSeek and Mistral gateways: the OpenAI-compatible Chat Completions API.
async fn chat_completions(
    provider: &Provider,
    model: &str,
    instructions: Option<&str>,
    message: &str,
    images: &[(String, String)],
) -> laravel::Result<String> {
    let body = json!({ "model": model, "messages": chat_messages(instructions, message, images, false) });
    let data = provider
        .send(provider.client(TEXT_TIMEOUT).post("chat/completions").json(body))
        .await?;

    let label = match provider.driver {
        Driver::DeepSeek => "DeepSeek",
        Driver::Mistral => "Mistral",
        _ => "Groq",
    };

    let mistral_error =
        provider.driver == Driver::Mistral && data.get("object").and_then(Value::as_str) == Some("error");

    if blank(&data) || isset(&data, "error") || mistral_error {
        return Err(AiError::Failed(format!(
            "{label} Error: [{}] {}",
            php_string(data.pointer("/error/type"), "unknown"),
            php_string(data.pointer("/error/message"), &format!("Unknown {label} error.")),
        ))
        .into());
    }

    Ok(text_of(data.pointer("/choices/0/message/content")))
}

/// The Ollama gateway: `api/chat`, unstreamed.
async fn ollama(
    provider: &Provider,
    model: &str,
    instructions: Option<&str>,
    message: &str,
    images: &[(String, String)],
) -> laravel::Result<String> {
    let body = json!({
        "model": model,
        "messages": chat_messages(instructions, message, images, true),
        "stream": false,
    });
    let data = provider
        .send(provider.client(TEXT_TIMEOUT).post("api/chat").json(body))
        .await?;

    if blank(&data) || isset(&data, "error") {
        return Err(AiError::Failed(format!(
            "Ollama Error: {}",
            php_string(data.get("error"), "Unknown Ollama error.")
        ))
        .into());
    }

    Ok(text_of(data.pointer("/message/content")))
}

/// `mapMessagesToChat()`: the system instructions and the user message, its images as
/// `image_url` parts, or for Ollama as a list of base64 `images`.
fn chat_messages(instructions: Option<&str>, message: &str, images: &[(String, String)], ollama: bool) -> Vec<Value> {
    let mut messages = Vec::new();

    if let Some(instructions) = instructions {
        messages.push(json!({ "role": "system", "content": instructions }));
    }

    messages.push(if images.is_empty() {
        json!({ "role": "user", "content": message })
    } else if ollama {
        json!({
            "role": "user",
            "content": message,
            "images": images.iter().map(|(_, data)| data.as_str()).collect::<Vec<_>>(),
        })
    } else {
        let mut content = vec![json!({ "type": "text", "text": message })];
        content.extend(images.iter().map(
            |(mime, data)| json!({ "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{data}") } }),
        ));

        json!({ "role": "user", "content": content })
    });

    messages
}

/// `Image::of($prompt)->size($size)->quality($quality)->generate($provider, $model)->firstImage()`:
/// the first image the provider's model draws. Without a provider the `ai.default_for_images` one
/// draws, without a model the provider's default image model.
pub async fn generate_image(
    prompt: &str,
    size: Option<&str>,
    quality: Option<&str>,
    provider: Option<&str>,
    model: Option<&str>,
) -> laravel::Result<GeneratedImage> {
    if prompt.trim().is_empty() {
        return Err(laravel::Error::msg("A prompt is required to generate an image."));
    }

    let name = match provider {
        Some(provider) => provider.to_owned(),
        None => config::get("ai.default_for_images")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| laravel::Error::msg("No AI providers were configured."))?,
    };

    let provider = Provider::resolve(&name)?;

    if !matches!(provider.driver, Driver::OpenAi | Driver::Gemini | Driver::Xai) {
        return Err(laravel::Error::msg(format!(
            "Provider [{}] does not support image generation.",
            provider.class()
        )));
    }

    let model = model.map_or_else(|| provider.default_image_model(), str::to_owned);

    let images = match provider.driver {
        Driver::OpenAi => openai_image(&provider, &model, prompt, size, quality).await?,
        Driver::Gemini => gemini_image(&provider, &model, prompt, size, quality).await?,
        _ => xai_image(&provider, &model, prompt, size, quality).await?,
    };

    // `ImageResponse::firstImage()` reads `$this->images[0]`, which PHP reports as a missing key.
    images
        .into_iter()
        .next()
        .ok_or_else(|| laravel::Error::msg("Undefined array key 0"))
}

/// The OpenAI image gateway: `images/generations`.
async fn openai_image(
    provider: &Provider,
    model: &str,
    prompt: &str,
    size: Option<&str>,
    quality: Option<&str>,
) -> laravel::Result<Vec<GeneratedImage>> {
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("prompt".into(), json!(prompt));

    let size = size.map(|size| match size {
        "1:1" => "1024x1024",
        "2:3" => "1024x1536",
        "3:2" => "1536x1024",
        other => other,
    });
    if let Some(size) = size.filter(|size| !size.is_empty()) {
        body.insert("size".into(), json!(size));
    }
    if let Some(quality) = quality.filter(|quality| !quality.is_empty()) {
        body.insert("quality".into(), json!(quality));
    }

    if model.starts_with("gpt-image") {
        body.insert("moderation".into(), json!("low"));
    } else {
        body.insert("response_format".into(), json!("b64_json"));
    }

    let data = provider
        .send(
            provider
                .client(IMAGE_TIMEOUT)
                .post("images/generations")
                .json(Value::Object(body)),
        )
        .await?;

    Ok(data
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|image| GeneratedImage {
            image: text_of(image.get("b64_json")),
            mime: "image/png".to_owned(),
        })
        .collect())
}

/// The Gemini image gateway: `models/{model}:generateContent` answering with inline images.
async fn gemini_image(
    provider: &Provider,
    model: &str,
    prompt: &str,
    size: Option<&str>,
    quality: Option<&str>,
) -> laravel::Result<Vec<GeneratedImage>> {
    let image_size = match quality {
        Some("medium" | "2K") => "2K",
        Some("high" | "4K") => "4K",
        _ => "1K",
    };

    let mut image_config = Map::new();
    image_config.insert("imageSize".into(), json!(image_size));
    if let Some(aspect_ratio) = size.filter(|size| !size.is_empty()) {
        image_config.insert("aspectRatio".into(), json!(aspect_ratio));
    }

    let body = json!({
        "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
        "generationConfig": {
            "responseModalities": ["IMAGE", "TEXT"],
            "imageConfig": image_config,
        },
    });

    let data = provider
        .send(
            provider
                .client(IMAGE_TIMEOUT)
                .post(format!("models/{model}:generateContent"))
                .json(body),
        )
        .await?;

    Ok(data
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("inlineData").filter(|data| !data.is_null()))
        .map(|inline| GeneratedImage {
            image: text_of(inline.get("data")),
            mime: text_of(inline.get("mimeType")),
        })
        .collect())
}

/// The xAI image gateway: `images/generations` answering with one JPEG.
async fn xai_image(
    provider: &Provider,
    model: &str,
    prompt: &str,
    size: Option<&str>,
    quality: Option<&str>,
) -> laravel::Result<Vec<GeneratedImage>> {
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("prompt".into(), json!(prompt));
    body.insert("response_format".into(), json!("b64_json"));

    if let Some(aspect_ratio) = size.filter(|size| !size.is_empty()) {
        body.insert("aspect_ratio".into(), json!(aspect_ratio));
    }
    let resolution = match quality {
        Some("low" | "1K") => Some("1k"),
        Some("medium" | "2K" | "high" | "4K") => Some("2k"),
        _ => None,
    };
    if let Some(resolution) = resolution {
        body.insert("resolution".into(), json!(resolution));
    }

    let data = provider
        .send(
            provider
                .client(IMAGE_TIMEOUT)
                .post("images/generations")
                .json(Value::Object(body)),
        )
        .await?;

    // `$response['data'][0]['b64_json']`, which PHP reports by the first key missing.
    let image = data
        .get("data")
        .ok_or_else(|| laravel::Error::msg("Undefined array key \"data\""))?
        .get(0)
        .ok_or_else(|| laravel::Error::msg("Undefined array key 0"))?
        .get("b64_json")
        .ok_or_else(|| laravel::Error::msg("Undefined array key \"b64_json\""))?;

    Ok(vec![GeneratedImage {
        image: config::display(image),
        mime: "image/jpeg".to_owned(),
    }])
}
