//! Port of `packages/Webkul/Marketing/src/Models/Template.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::fake::{letters_name, short_paragraph};

#[model(table = "marketing_templates")]
pub struct Template {
    pub id: u32,
    pub name: String,
    pub status: String,
    pub content: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Marketing/src/Database/Factories/TemplateFactory.php`.
#[factory(Template)]
pub struct TemplateFactory;

impl TemplateFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Template> {
        let status = *fake.pick(&["active", "inactive", "draft"]);

        create!(Template {
            name: letters_name(fake),
            status,
            content: short_paragraph(fake),
        })
    }
}
