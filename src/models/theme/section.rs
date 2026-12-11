//! Port of `packages/Webkul/Theme/src/Models/Section.php`.

use laravel::model::{Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::fake::{default_channel, letters_name};
use crate::theme::SectionTypeEnum;
use crate::theme::section_schema;
use crate::theme::section_types::SectionType;

#[model(table = "theme_sections", hooks)]
pub struct Section {
    pub id: u32,
    pub theme_code: Option<String>,
    pub r#type: String,
    pub name: String,
    pub sort_order: i32,
    pub draft_sort_order: Option<i32>,
    #[default]
    pub status: bool,
    pub draft_status: Option<bool>,
    pub channel_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Section {
    /// `Section::IMAGE_CAROUSEL` and its siblings: deprecated aliases of `SectionTypeEnum` values.
    pub const IMAGE_CAROUSEL: &str = SectionTypeEnum::ImageCarousel.value();
    pub const PRODUCT_CAROUSEL: &str = SectionTypeEnum::ProductCarousel.value();
    pub const CATEGORY_CAROUSEL: &str = SectionTypeEnum::CategoryCarousel.value();
    pub const FOOTER_LINKS: &str = SectionTypeEnum::FooterLinks.value();
    pub const STATIC_CONTENT: &str = SectionTypeEnum::StaticContent.value();
    pub const SERVICES_CONTENT: &str = SectionTypeEnum::ServicesContent.value();

    /// `Section::TYPES`.
    pub const TYPES: [&str; 6] = [
        Self::IMAGE_CAROUSEL,
        Self::PRODUCT_CAROUSEL,
        Self::CATEGORY_CAROUSEL,
        Self::FOOTER_LINKS,
        Self::STATIC_CONTENT,
        Self::SERVICES_CONTENT,
    ];

    /// `$section->getTypeInstance()`: the type the section's theme handles it with.
    pub fn type_instance(&self) -> Option<SectionType> {
        section_schema::type_(self.theme_code.as_deref(), Some(&self.r#type))
    }
}

impl Hooks for Section {
    /// Puts a section created without a sort order after the last section, as
    /// `SectionFactory` does: a factory definition can't query the last one itself.
    async fn creating(section: &mut Draft<Self>) -> laravel::Result<()> {
        if section.get(Section::sort_order).is_none() {
            let last_id = Section::query().max(Section::id).await?.unwrap_or(0);
            section.set(Section::sort_order, last_id as i32 + 1);
        }

        Ok(())
    }

    /// `SectionObserver::deleted`: a section's uploads are filed under its own directory, so they
    /// go with it however it is deleted.
    async fn deleting(&self) -> laravel::Result<()> {
        let directory = crate::theme::sections::media_directory(self);

        if laravel::storage::directory_exists(&directory).await? {
            laravel::storage::delete_directory(&directory).await?;
        }

        Ok(())
    }
}

/// Port of `Admin/src/Database/Factories/SectionFactory.php`: never of a type a channel may hold
/// only one of, which a test that wants one asks for.
#[factory(Section)]
pub struct SectionFactory;

impl SectionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Section> {
        let r#type = *fake.pick(&["product_carousel", "category_carousel", "image_carousel"]);
        let (channel_id, theme_code) = default_channel();

        create!(Section {
            r#type,
            name: letters_name(fake),
            channel_id,
            theme_code,
            ..
        })
    }
}
