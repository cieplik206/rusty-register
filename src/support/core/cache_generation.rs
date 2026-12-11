//! Port of `Webkul\Core\Helpers\CacheGeneration`: the token each repository's cache keys are built
//! from, so bumping it leaves everything cached under the old one unreachable.

use std::collections::HashMap;

use laravel::cache;
use laravel::time::ToSpan;
use serde_json::Value;

/// Where the tokens resolved for the current request are held (`static::$tokens`).
const TOKENS: &str = "cache_generation.tokens";

/// The cache key a repository's token is kept under.
pub fn cache_key(repository: &str) -> String {
    format!("repository-generation:{repository}")
}

/// `CacheGeneration::get`: the token a repository's cache keys are built from, kept for the rest
/// of the request once resolved.
pub async fn get(repository: &str) -> laravel::Result<String> {
    if let Some(token) = tokens().remove(repository) {
        return Ok(token);
    }

    let token = match cache::get::<Value>(&cache_key(repository)).await? {
        Some(Value::String(token)) => token,
        _ => write(repository).await?,
    };

    remember(repository, &token);

    Ok(token)
}

/// `CacheGeneration::bump`: move a repository on to a fresh token.
pub async fn bump(repository: &str) -> laravel::Result<()> {
    let token = write(repository).await?;

    remember(repository, &token);

    Ok(())
}

/// `CacheGeneration::flush`: forget the tokens held for this request.
pub fn flush() {
    laravel::context::forget_hidden(TOKENS);
}

/// `write($repository)`: a fresh token, kept in the cache for good (`Cache::forever`).
async fn write(repository: &str) -> laravel::Result<String> {
    let token = laravel::str::random(16);

    cache::put(&cache_key(repository), &token, 100.years()).await?;

    Ok(token)
}

fn tokens() -> HashMap<String, String> {
    laravel::context::get_hidden(TOKENS).unwrap_or_default()
}

fn remember(repository: &str, token: &str) {
    let mut tokens = tokens();
    tokens.insert(repository.to_owned(), token.to_owned());

    laravel::context::add_hidden(TOKENS, tokens);
}
