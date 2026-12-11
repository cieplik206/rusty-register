//! Port of `packages/Webkul/Marketing/src/Models/Campaign.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::{Event, Template};
use crate::models::fake::current_channel_id;

#[model(table = "marketing_campaigns")]
pub struct Campaign {
    pub id: u32,
    pub name: String,
    pub subject: String,
    #[default]
    pub status: bool,
    pub spooling: Option<String>,
    pub channel_id: Option<u32>,
    pub customer_group_id: Option<u32>,
    pub marketing_template_id: Option<u32>,
    pub marketing_event_id: Option<u32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "marketing_event_id")]
    pub event: BelongsTo<Option<Event>>,
    #[belongs_to(foreign_key = "marketing_template_id")]
    pub email_template: BelongsTo<Option<Template>>,
}

/// Port of `Marketing/src/Database/Factories/CampaignFactory.php`.
#[factory(Campaign)]
pub struct CampaignFactory;

impl CampaignFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Campaign> {
        create!(Campaign {
            name: fake.words(3),
            subject: fake.sentence(),
            status: true,
            email_template: Template::factory(),
            event: Event::factory(),
            channel_id: current_channel_id(),
            customer_group_id: 1u32,
        })
    }
}
