//! Port of `packages/Webkul/Product/src/Models/ProductDownloadableLinkTranslation.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::ProductDownloadableLink;

#[model]
pub struct ProductDownloadableLinkTranslation {
    pub id: u32,
    pub product_downloadable_link_id: u32,
    pub locale: String,
    pub title: Option<String>,

    #[belongs_to(foreign_key = "product_downloadable_link_id")]
    pub link: BelongsTo<ProductDownloadableLink>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductDownloadableLinkTranslationFactory.php`.
#[factory(ProductDownloadableLinkTranslation)]
pub struct ProductDownloadableLinkTranslationFactory;

impl ProductDownloadableLinkTranslationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductDownloadableLinkTranslation> {
        create!(ProductDownloadableLinkTranslation {
            locale: "en",
            title: fake.word(),
            ..
        })
    }
}
