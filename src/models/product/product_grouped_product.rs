//! Port of `packages/Webkul/Product/src/Models/ProductGroupedProduct.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::Product;

#[model]
pub struct ProductGroupedProduct {
    pub id: u32,
    pub product_id: u32,
    pub associated_product_id: u32,
    #[default]
    pub qty: i32,
    #[default]
    pub sort_order: i32,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to(foreign_key = "associated_product_id")]
    pub associated_product: BelongsTo<Product>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductGroupedProductFactory.php`.
#[factory(ProductGroupedProduct)]
pub struct ProductGroupedProductFactory;

impl ProductGroupedProductFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductGroupedProduct> {
        create!(ProductGroupedProduct {
            qty: fake.number(10..=50),
            sort_order: 0,
            ..
        })
    }
}
