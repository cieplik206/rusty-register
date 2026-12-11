//! Port of `Webkul\Core\Repositories\CurrencyRepository`.

use serde_json::Value;

use super::RepositoryEntityDeleted;
use crate::events::{CurrencyDeleted, CurrencyDeleting};
use crate::models::core::Currency;

/// The PHP class the repository's events and cache are named by.
pub const REPOSITORY: &str = "Webkul\\Core\\Repositories\\CurrencyRepository";

/// `Currency::$fillable`.
const FILLABLE: [&str; 7] = [
    "code",
    "name",
    "symbol",
    "decimal",
    "group_separator",
    "decimal_separator",
    "currency_position",
];

/// `CurrencyRepository::create($data)`.
pub async fn create(data: &Value) -> laravel::Result<Currency> {
    let id = super::create_row(REPOSITORY, "currencies", &FILLABLE, data).await?;

    Currency::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}

/// `CurrencyRepository::update($data, $id)`.
pub async fn update(data: &Value, id: u32) -> laravel::Result<Currency> {
    Currency::find_or_fail(id).await?;

    super::update_row(REPOSITORY, "currencies", &FILLABLE, data, u64::from(id)).await?;

    Currency::find_or_fail(id).await
}

/// `CurrencyRepository::all()`, cached until a write invalidates it.
pub async fn all() -> laravel::Result<Vec<Currency>> {
    super::remember(REPOSITORY, "all", "[\"*\"]", || Currency::query().get()).await
}

/// `CurrencyRepository::delete($id)`: the last currency is never deleted.
pub async fn delete(id: u32) -> laravel::Result<bool> {
    CurrencyDeleting { id }.dispatch().await?;

    if Currency::query().count().await? == 1 {
        return Ok(false);
    }

    let currency = Currency::find_or_fail(id).await?;

    currency.delete().await?;

    RepositoryEntityDeleted {
        repository: REPOSITORY,
        id: u64::from(id),
    }
    .dispatch()
    .await?;

    CurrencyDeleted { id }.dispatch().await?;

    Ok(true)
}
