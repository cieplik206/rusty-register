//! Port of `Laravel\Ai\Enums\Lab` and the `Webkul\MagicAI\Enums\Models` enums
//! (`AiModelContract`).

/// The AI providers (`Laravel\Ai\Enums\Lab`) Magic AI registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lab {
    Anthropic,
    DeepSeek,
    Gemini,
    Groq,
    Mistral,
    Ollama,
    OpenAi,
    XAi,
}

impl Lab {
    /// The provider's value, as configuration and the SDK name it.
    pub fn value(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::DeepSeek => "deepseek",
            Self::Gemini => "gemini",
            Self::Groq => "groq",
            Self::Mistral => "mistral",
            Self::Ollama => "ollama",
            Self::OpenAi => "openai",
            Self::XAi => "xai",
        }
    }
}

/// A model a provider offers (a case of one of the `Enums\Models` enums).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AiModel {
    /// The model id the provider's API takes, such as `gemini-3.1-flash-image`.
    pub value: &'static str,
    /// The name the admin panel shows.
    pub label: &'static str,
    pub provider: Lab,
    /// Whether the model generates images rather than text.
    pub image: bool,
}

impl AiModel {
    /// `provider()`.
    pub fn provider(&self) -> Lab {
        self.provider
    }

    /// `isImageModel()`.
    pub fn is_image_model(&self) -> bool {
        self.image
    }

    /// `isTextModel()`.
    pub fn is_text_model(&self) -> bool {
        !self.image
    }
}

/// `AnthropicModel::cases()`.
const ANTHROPIC_MODELS: &[AiModel] = &[
    AiModel {
        value: "claude-fable-5-1",
        label: "Claude Fable 5.1",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-opus-5",
        label: "Claude Opus 5",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-sonnet-5",
        label: "Claude Sonnet 5",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-haiku-4-5-20251001",
        label: "Claude Haiku 4.5",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-opus-4-6",
        label: "Claude Opus 4.6",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-sonnet-4-6",
        label: "Claude Sonnet 4.6",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-opus-4-5-20251101",
        label: "Claude Opus 4.5",
        provider: Lab::Anthropic,
        image: false,
    },
    AiModel {
        value: "claude-sonnet-4-5-20250929",
        label: "Claude Sonnet 4.5",
        provider: Lab::Anthropic,
        image: false,
    },
];

/// `DeepSeekModel::cases()`.
const DEEPSEEK_MODELS: &[AiModel] = &[
    AiModel {
        value: "deepseek-v4-pro",
        label: "DeepSeek V4 Pro",
        provider: Lab::DeepSeek,
        image: false,
    },
    AiModel {
        value: "deepseek-flash",
        label: "DeepSeek V4.1 Flash",
        provider: Lab::DeepSeek,
        image: false,
    },
];

/// `GeminiModel::cases()`.
const GEMINI_MODELS: &[AiModel] = &[
    AiModel {
        value: "gemini-3.8-flash",
        label: "Gemini 3.8 Flash",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3.7-flash",
        label: "Gemini 3.7 Flash",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3.6-flash",
        label: "Gemini 3.6 Flash",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3.5-flash-lite",
        label: "Gemini 3.5 Flash-Lite",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3.1-flash-lite",
        label: "Gemini 3.1 Flash-Lite",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3.1-pro-preview",
        label: "Gemini 3.1 Pro (Preview)",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3-flash-preview",
        label: "Gemini 3 Flash (Preview)",
        provider: Lab::Gemini,
        image: false,
    },
    AiModel {
        value: "gemini-3-pro-image",
        label: "Nano Banana Pro (Gemini 3 Pro Image)",
        provider: Lab::Gemini,
        image: true,
    },
    AiModel {
        value: "gemini-3.1-flash-image",
        label: "Nano Banana 2 (Gemini 3.1 Flash Image)",
        provider: Lab::Gemini,
        image: true,
    },
    AiModel {
        value: "gemini-3.1-flash-lite-image",
        label: "Nano Banana 2 Lite (Gemini 3.1 Flash-Lite Image)",
        provider: Lab::Gemini,
        image: true,
    },
];

/// `GroqModel::cases()`.
const GROQ_MODELS: &[AiModel] = &[
    AiModel {
        value: "openai/gpt-oss-120b",
        label: "GPT-OSS 120B",
        provider: Lab::Groq,
        image: false,
    },
    AiModel {
        value: "openai/gpt-oss-20b",
        label: "GPT-OSS 20B",
        provider: Lab::Groq,
        image: false,
    },
];

/// `MistralModel::cases()`.
const MISTRAL_MODELS: &[AiModel] = &[
    AiModel {
        value: "mistral-large-latest",
        label: "Mistral Large (Latest)",
        provider: Lab::Mistral,
        image: false,
    },
    AiModel {
        value: "mistral-medium-latest",
        label: "Mistral Medium (Latest)",
        provider: Lab::Mistral,
        image: false,
    },
    AiModel {
        value: "mistral-small-latest",
        label: "Mistral Small (Latest)",
        provider: Lab::Mistral,
        image: false,
    },
    AiModel {
        value: "mistral-large-2512",
        label: "Mistral Large 3",
        provider: Lab::Mistral,
        image: false,
    },
    AiModel {
        value: "mistral-medium-3-5",
        label: "Mistral Medium 3.5",
        provider: Lab::Mistral,
        image: false,
    },
    AiModel {
        value: "mistral-small-2603",
        label: "Mistral Small 4",
        provider: Lab::Mistral,
        image: false,
    },
];

/// `OllamaModel::cases()`.
const OLLAMA_MODELS: &[AiModel] = &[
    AiModel {
        value: "gemma4:26b",
        label: "Gemma 4 26B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "gemma4:12b",
        label: "Gemma 4 12B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "gemma3:27b",
        label: "Gemma 3 27B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "gemma3:12b",
        label: "Gemma 3 12B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "gemma3:4b",
        label: "Gemma 3 4B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "qwen3.8:27b",
        label: "Qwen 3.8 27B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "qwen3:30b",
        label: "Qwen 3 30B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "qwen3:8b",
        label: "Qwen 3 8B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "qwen2.5:7b",
        label: "Qwen 2.5 7B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "gpt-oss:120b",
        label: "GPT-OSS 120B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "gpt-oss:latest",
        label: "GPT-OSS 20B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "llama4:maverick",
        label: "LLaMA 4 Maverick",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "llama4:scout",
        label: "LLaMA 4 Scout",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "llama3.3:70b",
        label: "LLaMA 3.3 70B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "llama3.1:8b",
        label: "LLaMA 3.1 8B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "llama3.2:3b",
        label: "LLaMA 3.2 3B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "llama3.2:1b",
        label: "LLaMA 3.2 1B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "deepseek-r1:14b",
        label: "DeepSeek R1 14B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "deepseek-r1:8b",
        label: "DeepSeek R1 8B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "deepseek-r1:8b-0528-qwen3-q4_K_M",
        label: "DeepSeek R1 8B Pinned",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "mistral-small3.2:24b",
        label: "Mistral Small 3.2 24B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "mistral:7b",
        label: "Mistral 7B",
        provider: Lab::Ollama,
        image: false,
    },
    AiModel {
        value: "phi4",
        label: "Phi 4",
        provider: Lab::Ollama,
        image: false,
    },
];

/// `OpenAiModel::cases()`.
const OPENAI_MODELS: &[AiModel] = &[
    AiModel {
        value: "gpt-6-astra",
        label: "GPT-6 Astra",
        provider: Lab::OpenAi,
        image: false,
    },
    AiModel {
        value: "gpt-5.6-sol",
        label: "GPT-5.6 Sol",
        provider: Lab::OpenAi,
        image: false,
    },
    AiModel {
        value: "gpt-5.6-terra",
        label: "GPT-5.6 Terra",
        provider: Lab::OpenAi,
        image: false,
    },
    AiModel {
        value: "gpt-5.6-luna",
        label: "GPT-5.6 Luna",
        provider: Lab::OpenAi,
        image: false,
    },
    AiModel {
        value: "gpt-4.1",
        label: "GPT-4.1",
        provider: Lab::OpenAi,
        image: false,
    },
    AiModel {
        value: "gpt-4.1-mini",
        label: "GPT-4.1 Mini",
        provider: Lab::OpenAi,
        image: false,
    },
    AiModel {
        value: "gpt-image-2.5-sunburst",
        label: "GPT Image 2.5 Sunburst",
        provider: Lab::OpenAi,
        image: true,
    },
    AiModel {
        value: "gpt-image-2.5-flare",
        label: "GPT Image 2.5 Flare",
        provider: Lab::OpenAi,
        image: true,
    },
    AiModel {
        value: "gpt-image-2",
        label: "GPT Image 2",
        provider: Lab::OpenAi,
        image: true,
    },
];

/// `XAiModel::cases()`.
const XAI_MODELS: &[AiModel] = &[
    AiModel {
        value: "grok-4.7",
        label: "Grok 4.7",
        provider: Lab::XAi,
        image: false,
    },
    AiModel {
        value: "grok-4.6",
        label: "Grok 4.6",
        provider: Lab::XAi,
        image: false,
    },
    AiModel {
        value: "grok-4.5",
        label: "Grok 4.5",
        provider: Lab::XAi,
        image: false,
    },
    AiModel {
        value: "grok-4.3",
        label: "Grok 4.3",
        provider: Lab::XAi,
        image: false,
    },
    AiModel {
        value: "grok-4.20-0309-non-reasoning",
        label: "Grok 4.20 (Non-Reasoning)",
        provider: Lab::XAi,
        image: false,
    },
    AiModel {
        value: "grok-imagine-image-2.0",
        label: "Grok Imagine Image 2.0",
        provider: Lab::XAi,
        image: true,
    },
    AiModel {
        value: "grok-imagine-image",
        label: "Grok Imagine Image",
        provider: Lab::XAi,
        image: true,
    },
];

/// A registered provider (`AiProvider::$providers`): its label, models and recommended ones.
pub struct ProviderEntry {
    pub provider: Lab,
    pub label: &'static str,
    pub models: &'static [AiModel],
    pub default_text_model: Option<&'static str>,
    pub default_image_model: Option<&'static str>,
}

/// `AiProvider::$providers`, in the order Magic AI registers them.
pub const PROVIDERS: &[ProviderEntry] = &[
    ProviderEntry {
        provider: Lab::Anthropic,
        label: "Anthropic",
        models: ANTHROPIC_MODELS,
        default_text_model: Some("claude-sonnet-5"),
        default_image_model: None,
    },
    ProviderEntry {
        provider: Lab::DeepSeek,
        label: "DeepSeek",
        models: DEEPSEEK_MODELS,
        default_text_model: Some("deepseek-flash"),
        default_image_model: None,
    },
    ProviderEntry {
        provider: Lab::Gemini,
        label: "Gemini",
        models: GEMINI_MODELS,
        default_text_model: Some("gemini-3.8-flash"),
        default_image_model: Some("gemini-3.1-flash-image"),
    },
    ProviderEntry {
        provider: Lab::Groq,
        label: "Groq",
        models: GROQ_MODELS,
        default_text_model: Some("openai/gpt-oss-20b"),
        default_image_model: None,
    },
    ProviderEntry {
        provider: Lab::Mistral,
        label: "Mistral",
        models: MISTRAL_MODELS,
        default_text_model: Some("mistral-small-latest"),
        default_image_model: None,
    },
    ProviderEntry {
        provider: Lab::Ollama,
        label: "Ollama",
        models: OLLAMA_MODELS,
        default_text_model: Some("llama3.2:3b"),
        default_image_model: None,
    },
    ProviderEntry {
        provider: Lab::OpenAi,
        label: "OpenAI",
        models: OPENAI_MODELS,
        default_text_model: Some("gpt-5.6-terra"),
        default_image_model: Some("gpt-image-2.5-flare"),
    },
    ProviderEntry {
        provider: Lab::XAi,
        label: "xAI",
        models: XAI_MODELS,
        default_text_model: Some("grok-4.3"),
        default_image_model: Some("grok-imagine-image"),
    },
];
