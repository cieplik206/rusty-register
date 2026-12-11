//! Port of `packages/Webkul/Tax/src/Models/TaxMap.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model(table = "tax_categories_tax_rates")]
pub struct TaxMap {
    pub id: u32,
    pub tax_category_id: u32,
    pub tax_rate_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Tax/src/Database/Factories/TaxMapFactory.php`, which defines no column: pass the
/// `tax_category_id` and `tax_rate_id`.
#[factory(TaxMap)]
pub struct TaxMapFactory;

impl TaxMapFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<TaxMap> {
        create!(TaxMap { .. })
    }
}
