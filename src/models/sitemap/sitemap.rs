//! Port of `packages/Webkul/Sitemap/src/Models/Sitemap.php`.

use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::core::Channel;

#[model]
pub struct Sitemap {
    pub id: u32,
    pub file_name: String,
    pub path: String,
    pub additional: Option<serde_json::Value>,
    pub generated_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(table = "sitemap_channels")]
    pub channels: BelongsToMany<Channel>,
}

/// Port of `Marketing/src/Database/Factories/SitemapFactory.php`.
#[factory(Sitemap)]
pub struct SitemapFactory;

impl SitemapFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Sitemap> {
        create!(Sitemap {
            file_name: format!("{}.xml", fake.word().to_lowercase()),
            path: "/",
        })
    }
}
