//! Port of `packages/Webkul/Core/src/Models/SubscribersList.php`.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::fake::{current_channel_id, uniqid};

#[model(table = "subscribers_list")]
pub struct SubscribersList {
    pub id: u32,
    pub email: String,
    #[default]
    pub is_subscribed: bool,
    #[serde(skip_serializing)]
    pub token: Option<String>,
    pub customer_id: Option<u32>,
    pub channel_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// Port of `Core/src/Database/Factories/SubscriberListFactory.php`.
#[factory(SubscribersList)]
pub struct SubscribersListFactory;

impl SubscribersListFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SubscribersList> {
        create!(SubscribersList {
            email: fake.email(),
            channel_id: current_channel_id(),
            is_subscribed: true,
            token: uniqid(),
        })
    }
}
