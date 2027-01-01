//! Bagisto's `Webkul\Inventory` package: `InventorySourceRepository`.

use serde_json::Value;

use crate::models::inventory::InventorySource;
use crate::support::core::repositories::{create_row, delete_row, update_row};

pub mod holds;
pub mod levels;

/// The PHP class the repository's events and cache are named by.
pub const INVENTORY_SOURCE_REPOSITORY: &str = "Webkul\\Inventory\\Repositories\\InventorySourceRepository";

const TABLE: &str = "inventory_sources";

/// `InventorySource::$guarded = ['_token']`: every column but the key and timestamps.
const FILLABLE: [&str; 16] = [
    "code",
    "name",
    "description",
    "contact_name",
    "contact_email",
    "contact_number",
    "contact_fax",
    "country",
    "state",
    "city",
    "street",
    "postcode",
    "priority",
    "latitude",
    "longitude",
    "status",
];

/// `InventorySourceRepository::create($data)`.
pub async fn create(data: &Value) -> laravel::Result<InventorySource> {
    let id = create_row(INVENTORY_SOURCE_REPOSITORY, TABLE, &FILLABLE, data).await?;

    InventorySource::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}

/// `InventorySourceRepository::update($data, $id)`.
pub async fn update(data: &Value, id: u32) -> laravel::Result<InventorySource> {
    InventorySource::find_or_fail(id).await?;

    update_row(INVENTORY_SOURCE_REPOSITORY, TABLE, &FILLABLE, data, u64::from(id)).await?;

    InventorySource::find_or_fail(id).await
}

/// `InventorySourceRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    InventorySource::find_or_fail(id).await?;

    delete_row(INVENTORY_SOURCE_REPOSITORY, TABLE, u64::from(id)).await
}
