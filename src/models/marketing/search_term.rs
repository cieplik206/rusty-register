//! Port of `packages/Webkul/Marketing/src/Models/SearchTerm.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::fake::{current_channel_id, current_locale_code};

#[model]
pub struct SearchTerm {
    pub id: u32,
    pub term: String,
    #[default]
    pub results: i32,
    #[default]
    pub uses: i32,
    pub redirect_url: Option<String>,
    #[default]
    pub display_in_suggested_terms: bool,
    pub locale: String,
    pub channel_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Marketing/src/Database/Factories/SearchTermsFactory.php`.
#[factory(SearchTerm)]
pub struct SearchTermFactory;

impl SearchTermFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SearchTerm> {
        let term = *fake.pick(&["jackets", "phone", "computers", "electronics"]);

        create!(SearchTerm {
            term: format!("{term} {:06}", fake.unique().number(0..=999_999_u32)),
            redirect_url: fake.url(),
            channel_id: current_channel_id(),
            locale: current_locale_code(),
        })
    }
}
