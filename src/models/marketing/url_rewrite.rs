//! Port of `packages/Webkul/Marketing/src/Models/URLRewrite.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::fake::current_locale_code;

#[model(table = "url_rewrites")]
pub struct URLRewrite {
    pub id: u32,
    pub entity_type: String,
    pub request_path: String,
    pub target_path: String,
    pub redirect_type: Option<String>,
    pub locale: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Marketing/src/Database/Factories/UrlRewriteFactory.php`.
#[factory(URLRewrite)]
pub struct URLRewriteFactory;

impl URLRewriteFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<URLRewrite> {
        let entity_type = *fake.pick(&["product", "category", "cms_page"]);
        let redirect_type = *fake.pick(&["302", "301"]);

        create!(URLRewrite {
            entity_type,
            request_path: fake.url(),
            target_path: fake.url(),
            redirect_type,
            locale: current_locale_code(),
        })
    }
}
