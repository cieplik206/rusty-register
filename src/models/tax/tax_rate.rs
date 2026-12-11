//! Port of `packages/Webkul/Tax/src/Models/TaxRate.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct TaxRate {
    pub id: u32,
    pub identifier: String,
    #[default]
    pub is_zip: bool,
    pub zip_code: Option<String>,
    pub zip_from: Option<String>,
    pub zip_to: Option<String>,
    pub state: String,
    pub country: String,
    pub tax_rate: Decimal,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Tax/src/Database/Factories/TaxRateFactory.php`.
#[factory(TaxRate)]
pub struct TaxRateFactory;

impl TaxRateFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TaxRate> {
        create!(TaxRate {
            identifier: fake.uuid().to_string(),
            is_zip: false,
            zip_code: "*",
            zip_from: None::<String>,
            zip_to: None::<String>,
            state: "",
            country: fake.country_code(),
            tax_rate: fake.decimal(3..=25, 2),
        })
    }
}
