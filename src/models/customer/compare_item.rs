//! Port of `packages/Webkul/Customer/src/Models/CompareItem.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Customer;
use crate::models::product::Product;

#[model]
pub struct CompareItem {
    pub id: u32,
    pub product_id: u32,
    pub customer_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
}

/// Port of `packages/Webkul/Customer/src/Database/Factories/CompareItemFactory.php`, whose
/// definition is empty: the caller gives the customer and the product.
#[factory(CompareItem)]
pub struct CompareItemFactory;

impl CompareItemFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<CompareItem> {
        create!(CompareItem { .. })
    }
}
