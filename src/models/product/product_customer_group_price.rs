//! Port of `packages/Webkul/Product/src/Models/ProductCustomerGroupPrice.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::Product;
use crate::models::customer::CustomerGroup;

#[model]
pub struct ProductCustomerGroupPrice {
    pub id: u64,
    #[default]
    pub qty: i32,
    pub value_type: String,
    #[default]
    pub value: Decimal,
    pub product_id: u32,
    pub customer_group_id: Option<u32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub unique_id: Option<String>,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to]
    pub customer_group: BelongsTo<Option<CustomerGroup>>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductCustomerGroupPriceFactory.php`,
/// whose definition is empty: the caller gives the product, the group and the price.
#[factory(ProductCustomerGroupPrice)]
pub struct ProductCustomerGroupPriceFactory;

impl ProductCustomerGroupPriceFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<ProductCustomerGroupPrice> {
        create!(ProductCustomerGroupPrice { .. })
    }
}
