//! Port of `packages/Webkul/Product/src/Models/ProductOrderedInventory.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::Product;

#[model]
pub struct ProductOrderedInventory {
    pub id: u32,
    #[default]
    pub qty: i32,
    pub product_id: u32,
    pub channel_id: u32,

    #[belongs_to]
    pub product: BelongsTo<Product>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductOrderedInventoryFactory.php`.
#[factory(ProductOrderedInventory)]
pub struct ProductOrderedInventoryFactory;

impl ProductOrderedInventoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductOrderedInventory> {
        create!(ProductOrderedInventory {
            qty: fake.number(100..=200),
            channel_id: 1u32,
            ..
        })
    }
}
