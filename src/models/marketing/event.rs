//! Port of `packages/Webkul/Marketing/src/Models/Event.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil;

use crate::models::fake::{letters_name, short_paragraph};

#[model(table = "marketing_events")]
pub struct Event {
    pub id: u32,
    pub name: String,
    pub description: Option<String>,
    pub date: Option<civil::Date>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Marketing/src/Database/Factories/EventFactory.php`.
#[factory(Event)]
pub struct EventFactory;

impl EventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Event> {
        create!(Event {
            name: letters_name(fake),
            description: short_paragraph(fake),
            date: fake.date_between(civil::date(1970, 1, 1), laravel::now()),
        })
    }
}
