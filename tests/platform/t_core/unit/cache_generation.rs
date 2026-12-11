//! Port of `Core/tests/Unit/CacheGenerationTest.php`.

use app::support::core::cache_generation;
use laravel::cache;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

/// A repository name no other test holds a token for.
fn probe_repository() -> String {
    let random = laravel::str::random(8);
    let mut studly = random[..1].to_uppercase();
    studly.push_str(&random[1..]);

    format!("Webkul\\Probe\\Repositories\\{studly}Repository")
}

/// The key a repository's token is kept under in the cache.
fn generation_key_of(repository: &str) -> String {
    format!("repository-generation:{repository}")
}

/// `Cache::forever($key, $value)`.
async fn cache_forever(key: &str, value: Value) -> laravel::Result<()> {
    cache::put(key, value, 100.years()).await
}

// ============================================================================
// Tokens
// ============================================================================

#[laravel::test]
async fn should_hand_out_a_token_and_keep_it_for_the_rest_of_the_request(_app: Application) -> laravel::Result<()> {
    let repository = probe_repository();

    let token = cache_generation::get(&repository).await?;

    assert_eq!(token.chars().count(), 16);
    assert_eq!(cache_generation::get(&repository).await?, token);
    assert_eq!(
        cache::get::<Value>(&generation_key_of(&repository)).await?,
        Some(json!(token))
    );
    Ok(())
}

#[laravel::test]
async fn should_resolve_the_persisted_token_again_once_the_request_tokens_are_flushed(
    _app: Application,
) -> laravel::Result<()> {
    let repository = probe_repository();

    let token = cache_generation::get(&repository).await?;

    cache_generation::flush();

    assert_eq!(cache_generation::get(&repository).await?, token);
    Ok(())
}

#[laravel::test]
async fn should_adopt_a_token_another_request_has_already_persisted(_app: Application) -> laravel::Result<()> {
    let repository = probe_repository();

    cache_forever(&generation_key_of(&repository), json!("persisted-token")).await?;

    assert_eq!(cache_generation::get(&repository).await?, "persisted-token");
    Ok(())
}

#[laravel::test]
async fn should_replace_a_persisted_token_that_is_not_a_string(_app: Application) -> laravel::Result<()> {
    let repository = probe_repository();

    cache_forever(&generation_key_of(&repository), json!(42)).await?;

    let token = cache_generation::get(&repository).await?;

    assert_eq!(token.chars().count(), 16);
    assert_eq!(
        cache::get::<Value>(&generation_key_of(&repository)).await?,
        Some(json!(token))
    );
    Ok(())
}

// ============================================================================
// Bumping
// ============================================================================

#[laravel::test]
async fn should_move_a_repository_on_to_a_new_token_when_bumped(_app: Application) -> laravel::Result<()> {
    let repository = probe_repository();

    let token = cache_generation::get(&repository).await?;

    cache_generation::bump(&repository).await?;

    let bumped = cache_generation::get(&repository).await?;

    assert_ne!(bumped, token);
    assert_eq!(
        cache::get::<Value>(&generation_key_of(&repository)).await?,
        Some(json!(bumped))
    );

    cache_generation::flush();

    assert_eq!(cache_generation::get(&repository).await?, bumped);
    Ok(())
}

#[laravel::test]
async fn should_keep_the_tokens_of_different_repositories_apart(_app: Application) -> laravel::Result<()> {
    let first = probe_repository();

    let second = probe_repository();

    let second_token = cache_generation::get(&second).await?;

    assert_ne!(cache_generation::get(&first).await?, second_token);

    cache_generation::bump(&first).await?;

    assert_eq!(cache_generation::get(&second).await?, second_token);
    Ok(())
}
