//! Ports of the Core package's repositories (`Webkul\Core\Repositories`), whose reads are cached
//! until a write invalidates them, and of the Prettus repository events they dispatch.

pub mod channels;
pub mod currencies;
pub mod exchange_rates;
pub mod fill;
pub mod locales;

use laravel::cache;
use laravel::db::{self, col};
use laravel::event::{Event, listener};
use laravel::time::ToSpan;
use md5::{Digest, Md5};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::cache_generation;

/// `Prettus\Repository\Events\RepositoryEntityCreated`: a repository created a row.
#[derive(Event, Debug, Clone)]
pub struct RepositoryEntityCreated {
    /// The repository, as its PHP class names it (`Webkul\Core\Repositories\ChannelRepository`).
    pub repository: &'static str,
    pub id: u64,
}

/// `Prettus\Repository\Events\RepositoryEntityUpdated`: a repository updated a row.
#[derive(Event, Debug, Clone)]
pub struct RepositoryEntityUpdated {
    pub repository: &'static str,
    pub id: u64,
}

/// `Prettus\Repository\Events\RepositoryEntityDeleted`: a repository deleted a row.
#[derive(Event, Debug, Clone)]
pub struct RepositoryEntityDeleted {
    pub repository: &'static str,
    pub id: u64,
}

/// An uploaded file a repository stores, as the request carries it (`UploadedFile`).
#[derive(Debug, Clone)]
pub struct Upload {
    pub client_name: String,
    pub contents: Vec<u8>,
}

/// `repository.cache.minutes`: how long a cached read is kept.
const CACHE_MINUTES: i64 = 10080;

/// `CacheableRepository`'s cached read: `fetch`'s result under the key `getCacheKey($method, $args)`
/// builds from the repository's cache generation, so a write that bumps it leaves the old entry
/// unreachable.
///
/// The key leaves out `request()->fullUrl()`, which keys PHP's reads by the page asking, and the
/// pushed criteria: none of these repositories push any, so the cached rows are the same.
async fn remember<T, F, Fut>(repository: &str, method: &str, args: &str, fetch: F) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    let token = cache_generation::get(repository).await?;

    let digest: String = Md5::digest(format!("{token}{args}").as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    cache::remember(
        &format!("{repository}@{method}-{digest}"),
        CACHE_MINUTES.minutes(),
        fetch,
    )
    .await
}

/// `Webkul\Core\Listeners\CleanCacheRepository::handle`: a write moves the repository on to a new
/// cache generation. A failure is logged, never raised.
async fn clean_cache_repository(repository: &str) {
    if let Err(error) = cache_generation::bump(repository).await {
        tracing::error!("{error}");
    }
}

/// `RepositoryEntityCreated` → `CleanCacheRepository`.
#[listener]
pub async fn clean_cache_on_created(event: Event<RepositoryEntityCreated>) {
    clean_cache_repository(event.repository).await;
}

/// `RepositoryEntityUpdated` → `CleanCacheRepository`.
#[listener]
pub async fn clean_cache_on_updated(event: Event<RepositoryEntityUpdated>) {
    clean_cache_repository(event.repository).await;
}

/// `RepositoryEntityDeleted` → `CleanCacheRepository`.
#[listener]
pub async fn clean_cache_on_deleted(event: Event<RepositoryEntityDeleted>) {
    clean_cache_repository(event.repository).await;
}

/// Prettus `BaseRepository::create($attributes)`: the model's fillable `attributes` saved with its
/// timestamps, announced with `RepositoryEntityCreated`. Returns the new row's id.
pub async fn create_row(
    repository: &'static str,
    table: &str,
    fillable: &[&str],
    attributes: &Value,
) -> laravel::Result<u64> {
    let id = db::table(table)
        .insert_get_id(
            fill::fillable_row(table, attributes, fillable)
                .await?
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u64::try_from(id).unwrap_or_default();

    RepositoryEntityCreated { repository, id }.dispatch().await?;

    Ok(id)
}

/// Prettus `BaseRepository::update($attributes, $id)` of a row the caller found: its fillable
/// `attributes` saved with a fresh `updated_at`, announced with `RepositoryEntityUpdated`.
pub async fn update_row(
    repository: &'static str,
    table: &str,
    fillable: &[&str],
    attributes: &Value,
    id: u64,
) -> laravel::Result<()> {
    db::table(table)
        .filter(col("id").eq(id))
        .update(
            fill::fillable_row(table, attributes, fillable)
                .await?
                .set("updated_at", laravel::now()),
        )
        .await?;

    RepositoryEntityUpdated { repository, id }.dispatch().await?;

    Ok(())
}

/// Prettus `BaseRepository::delete($id)` of a row the caller found, announced with
/// `RepositoryEntityDeleted`.
pub async fn delete_row(repository: &'static str, table: &str, id: u64) -> laravel::Result<()> {
    db::table(table).filter(col("id").eq(id)).delete().await?;

    RepositoryEntityDeleted { repository, id }.dispatch().await?;

    Ok(())
}
