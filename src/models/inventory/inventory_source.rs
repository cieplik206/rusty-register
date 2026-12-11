//! Port of `packages/Webkul/Inventory/src/Models/InventorySource.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::fake::{letters_name, lexify};

#[model]
#[derive(serde::Deserialize)]
pub struct InventorySource {
    pub id: u32,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub contact_name: String,
    pub contact_email: String,
    pub contact_number: String,
    pub contact_fax: Option<String>,
    pub country: String,
    pub state: String,
    pub city: String,
    pub street: String,
    pub postcode: String,
    #[default]
    pub priority: i32,
    pub latitude: Option<Decimal>,
    pub longitude: Option<Decimal>,
    #[default]
    pub status: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Inventory/src/Database/Factories/InventorySourceFactory.php`.
#[factory(InventorySource)]
pub struct InventorySourceFactory;

impl InventorySourceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<InventorySource> {
        create!(InventorySource {
            code: lexify(fake, "source_??????????"),
            name: fake.unique().word(),
            description: fake.sentence(),
            contact_name: letters_name(fake),
            contact_email: fake.email(),
            contact_number: fake.phone_number(),
            country: fake.country_code(),
            state: fake.state(),
            city: fake.city(),
            street: fake.street_address(),
            postcode: fake.postal_code(),
            priority: 0,
            status: true,
        })
    }
}
