//! Port of `packages/Webkul/Product/src/Models/ProductInventory.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::Product;
use crate::models::inventory::InventorySource;

#[model]
pub struct ProductInventory {
    pub id: u32,
    #[default]
    pub qty: i32,
    pub product_id: u32,
    #[default]
    pub vendor_id: i32,
    pub inventory_source_id: u32,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to]
    pub inventory_source: BelongsTo<InventorySource>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductInventoryFactory.php`.
#[factory(ProductInventory)]
pub struct ProductInventoryFactory;

impl ProductInventoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductInventory> {
        create!(ProductInventory {
            qty: fake.number(100..=200),
            ..
        })
    }
}
