//! Ports of `Webkul\Tax\Repositories\TaxCategoryRepository` and `TaxRateRepository`.

use serde_json::Value;

use crate::models::tax::{TaxCategory, TaxRate};
use crate::support::core::repositories::{create_row, delete_row, fill, update_row};

/// The PHP classes the repositories' events and cache are named by.
pub const TAX_CATEGORY_REPOSITORY: &str = "Webkul\\Tax\\Repositories\\TaxCategoryRepository";
pub const TAX_RATE_REPOSITORY: &str = "Webkul\\Tax\\Repositories\\TaxRateRepository";

/// `TaxCategory::$fillable`.
const TAX_CATEGORY_FILLABLE: [&str; 3] = ["code", "name", "description"];

/// `TaxRate::$fillable`.
const TAX_RATE_FILLABLE: [&str; 8] = [
    "identifier",
    "is_zip",
    "zip_code",
    "zip_from",
    "zip_to",
    "state",
    "country",
    "tax_rate",
];

/// `TaxCategoryRepository::create($data)`.
pub async fn create_tax_category(data: &Value) -> laravel::Result<TaxCategory> {
    let id = create_row(TAX_CATEGORY_REPOSITORY, "tax_categories", &TAX_CATEGORY_FILLABLE, data).await?;

    TaxCategory::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}

/// `TaxCategoryRepository::update($data, $id)`.
pub async fn update_tax_category(data: &Value, id: u32) -> laravel::Result<TaxCategory> {
    TaxCategory::find_or_fail(id).await?;

    update_row(
        TAX_CATEGORY_REPOSITORY,
        "tax_categories",
        &TAX_CATEGORY_FILLABLE,
        data,
        u64::from(id),
    )
    .await?;

    TaxCategory::find_or_fail(id).await
}

/// `$taxCategory->tax_rates()->sync($ids)`.
pub async fn sync_tax_rates(tax_category: &TaxCategory, ids: &Value) -> laravel::Result<()> {
    fill::sync(
        "tax_categories_tax_rates",
        "tax_category_id",
        u64::from(tax_category.id),
        "tax_rate_id",
        ids,
    )
    .await
}

/// `TaxRateRepository::create($data)`.
pub async fn create_tax_rate(data: &Value) -> laravel::Result<TaxRate> {
    let id = create_row(TAX_RATE_REPOSITORY, "tax_rates", &TAX_RATE_FILLABLE, data).await?;

    TaxRate::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}

/// `TaxRateRepository::update($data, $id)`.
pub async fn update_tax_rate(data: &Value, id: u32) -> laravel::Result<TaxRate> {
    TaxRate::find_or_fail(id).await?;

    update_row(
        TAX_RATE_REPOSITORY,
        "tax_rates",
        &TAX_RATE_FILLABLE,
        data,
        u64::from(id),
    )
    .await?;

    TaxRate::find_or_fail(id).await
}

/// `TaxRateRepository::delete($id)`.
pub async fn delete_tax_rate(id: u32) -> laravel::Result<()> {
    TaxRate::find_or_fail(id).await?;

    delete_row(TAX_RATE_REPOSITORY, "tax_rates", u64::from(id)).await
}
