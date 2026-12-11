//! Port of `packages/Webkul/Product/src/Models/ProductAttributeValue.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::civil;

use super::Product;
use crate::models::attribute::Attribute;

#[model]
pub struct ProductAttributeValue {
    pub id: u32,
    pub locale: Option<String>,
    pub channel: Option<String>,
    pub text_value: Option<String>,
    pub boolean_value: Option<bool>,
    pub integer_value: Option<i32>,
    pub float_value: Option<Decimal>,
    pub datetime_value: Option<Timestamp>,
    pub date_value: Option<civil::Date>,
    pub json_value: Option<serde_json::Value>,
    pub product_id: u32,
    pub attribute_id: u32,
    pub unique_id: Option<String>,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to]
    pub attribute: BelongsTo<Attribute>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductAttributeValueFactory.php`,
/// whose definition is empty: the caller gives the product, the attribute and the value.
#[factory(ProductAttributeValue)]
pub struct ProductAttributeValueFactory;

impl ProductAttributeValueFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<ProductAttributeValue> {
        create!(ProductAttributeValue { .. })
    }
}
