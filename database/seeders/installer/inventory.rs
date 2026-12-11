//! `Inventory\InventorySourceTableSeeder`: the default warehouse.

use laravel::db::{self, values};

use super::{InstallParameters, sync_sequences, trans};

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("inventory_sources").delete().await?;

    let name = trans("inventory.inventory-sources.name", &params.default_locale);

    db::table("inventory_sources")
        .insert(values! {
            id: 1,
            code: "default",
            name: &name,
            contact_name: &name,
            contact_email: "warehouse@example.com",
            contact_number: "1234567899",
            status: true,
            country: "US",
            state: "MI",
            street: "12th Street",
            city: "Detroit",
            postcode: "48127",
        })
        .await?;

    sync_sequences(&["inventory_sources"]).await
}
