//! Port of `packages/Webkul/Tax/src/Models/TaxCategory.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct TaxCategory {
    pub id: u32,
    pub code: String,
    pub name: String,
    pub description: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Tax/src/Database/Factories/TaxCategoryFactory.php`.
#[factory(TaxCategory)]
pub struct TaxCategoryFactory;

impl TaxCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TaxCategory> {
        create!(TaxCategory {
            code: fake.uuid().to_string(),
            name: fake.words(2),
            description: fake.sentence(),
        })
    }
}
