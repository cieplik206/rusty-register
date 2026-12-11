//! Port of `packages/Webkul/Category/src/Models/CategoryTranslation.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::Category;

#[model]
pub struct CategoryTranslation {
    pub id: u32,
    pub category_id: u32,
    pub name: String,
    pub slug: String,
    pub url_path: Option<String>,
    pub description: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub meta_keywords: Option<String>,
    pub logo_alt: Option<String>,
    pub banner_alt: Option<String>,
    pub locale_id: Option<u32>,
    pub locale: String,

    #[belongs_to]
    pub category: BelongsTo<Category>,
}

/// Port of `Category/src/Database/Factories/CategoryTranslationFactory.php`. Like the PHP factory,
/// it gives no category: create it through `Category::translations` or pass `category_id`.
#[factory(CategoryTranslation)]
pub struct CategoryTranslationFactory;

impl CategoryTranslationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CategoryTranslation> {
        let slug = fake.unique().slug();

        create!(CategoryTranslation {
            name: fake.word(),
            url_path: &slug,
            slug,
            description: fake.sentence(),
            locale: "en",
            locale_id: 1u32,
            ..
        })
    }
}
