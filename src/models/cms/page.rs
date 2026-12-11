//! Port of `packages/Webkul/CMS/src/Models/Page.php`.

use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::PageTranslation;
use crate::models::core::Channel;

#[model(table = "cms_pages")]
pub struct Page {
    pub id: u32,
    pub layout: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(foreign_key = "cms_page_id")]
    pub translations: HasMany<PageTranslation>,
    #[belongs_to_many(
        table = "cms_page_channels",
        foreign_join_key = "cms_page_id",
        related_join_key = "channel_id"
    )]
    pub channels: BelongsToMany<Channel>,
}

/// Port of `CMS/src/Database/Factories/PageFactory.php`.
#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Page> {
        create!(Page { layout: None::<String> })
    }

    /// `Page::factory()->hasTranslations()`.
    pub fn has_translations(self) -> Self {
        self.has(Page::translations, PageTranslation::factory())
    }
}
