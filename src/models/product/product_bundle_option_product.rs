//! Port of `packages/Webkul/Product/src/Models/ProductBundleOptionProduct.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::{Product, ProductBundleOption};

#[model]
pub struct ProductBundleOptionProduct {
    pub id: u32,
    pub product_id: u32,
    pub product_bundle_option_id: u32,
    #[default]
    pub qty: i32,
    #[default]
    pub is_user_defined: bool,
    #[default]
    pub is_default: bool,
    #[default]
    pub sort_order: i32,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to(foreign_key = "product_bundle_option_id")]
    pub bundle_option: BelongsTo<ProductBundleOption>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductBundleOptionProductFactory.php`.
#[factory(ProductBundleOptionProduct)]
pub struct ProductBundleOptionProductFactory;

impl ProductBundleOptionProductFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<ProductBundleOptionProduct> {
        create!(ProductBundleOptionProduct {
            qty: 1,
            is_user_defined: true,
            is_default: false,
            sort_order: 0,
            ..
        })
    }
}
