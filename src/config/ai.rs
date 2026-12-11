use laravel::config::Section;

/// The environment Bagisto's `config/ai.php` reads for the providers Magic AI offers. The rest of
/// that file is dumped to `resources/data/config/ai.json`, where the keys the admin panel stores
/// are laid over it at run time (`MagicAI::prepareProvider`).
#[derive(Debug, Clone, Section)]
pub struct Ai {
    #[env("ANTHROPIC_API_KEY")]
    pub anthropic_key: Option<String>,

    #[env("DEEPSEEK_API_KEY")]
    pub deepseek_key: Option<String>,

    #[env("GEMINI_API_KEY")]
    pub gemini_key: Option<String>,

    #[env("GROQ_API_KEY")]
    pub groq_key: Option<String>,

    #[env("MISTRAL_API_KEY")]
    pub mistral_key: Option<String>,

    #[env("OLLAMA_API_KEY")]
    pub ollama_key: Option<String>,

    /// Ollama's server; `config/ai.php` falls back to `http://localhost:11434`.
    #[env("OLLAMA_BASE_URL")]
    pub ollama_url: Option<String>,

    #[env("OPENAI_API_KEY")]
    pub openai_key: Option<String>,

    #[env("XAI_API_KEY")]
    pub xai_key: Option<String>,
}

impl Ai {
    /// The API key the environment gives the provider.
    pub fn key(&self, provider: &str) -> Option<&str> {
        match provider {
            "anthropic" => self.anthropic_key.as_deref(),
            "deepseek" => self.deepseek_key.as_deref(),
            "gemini" => self.gemini_key.as_deref(),
            "groq" => self.groq_key.as_deref(),
            "mistral" => self.mistral_key.as_deref(),
            "ollama" => self.ollama_key.as_deref(),
            "openai" => self.openai_key.as_deref(),
            "xai" => self.xai_key.as_deref(),
            _ => None,
        }
    }
}
