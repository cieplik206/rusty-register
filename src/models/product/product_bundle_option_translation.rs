//! Port of `packages/Webkul/Product/src/Models/ProductBundleOptionTranslation.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::ProductBundleOption;
use crate::support::translator;

#[model]
pub struct ProductBundleOptionTranslation {
    pub id: u32,
    pub locale: String,
    pub label: Option<String>,
    pub product_bundle_option_id: u32,

    #[belongs_to(foreign_key = "product_bundle_option_id")]
    pub bundle_option: BelongsTo<ProductBundleOption>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductBundleOptionTranslationFactory.php`.
#[factory(ProductBundleOptionTranslation)]
pub struct ProductBundleOptionTranslationFactory;

impl ProductBundleOptionTranslationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductBundleOptionTranslation> {
        create!(ProductBundleOptionTranslation {
            label: fake.words(3),
            locale: translator::locale(),
            ..
        })
    }
}
