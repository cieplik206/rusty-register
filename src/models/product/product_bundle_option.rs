//! Port of `packages/Webkul/Product/src/Models/ProductBundleOption.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};

use super::{Product, ProductBundleOptionProduct, ProductBundleOptionTranslation};

#[model]
pub struct ProductBundleOption {
    pub id: u32,
    pub product_id: u32,
    pub r#type: String,
    #[default]
    pub is_required: bool,
    #[default]
    pub sort_order: i32,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[has_many]
    pub bundle_option_products: HasMany<ProductBundleOptionProduct>,
    #[has_many]
    pub translations: HasMany<ProductBundleOptionTranslation>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductBundleOptionsFactory.php`.
#[factory(ProductBundleOption)]
pub struct ProductBundleOptionFactory;

impl ProductBundleOptionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductBundleOption> {
        create!(ProductBundleOption {
            r#type: *fake.pick(&["select", "radio", "checkbox", "multiselect"]),
            is_required: false,
            sort_order: 0,
            ..
        })
    }
}
