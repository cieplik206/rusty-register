//! Port of `packages/Webkul/Marketing/src/Models/SearchSynonym.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::fake::letters_name;

#[model]
pub struct SearchSynonym {
    pub id: u32,
    pub name: String,
    pub terms: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Marketing/src/Database/Factories/SearchSynonymFactory.php`.
#[factory(SearchSynonym)]
pub struct SearchSynonymFactory;

impl SearchSynonymFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SearchSynonym> {
        let terms = *fake.pick(&["jackets", "shoes", "footwear", "phone", "computers", "electronics"]);

        create!(SearchSynonym {
            terms,
            name: letters_name(fake),
        })
    }
}
